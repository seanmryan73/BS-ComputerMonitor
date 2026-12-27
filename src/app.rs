// Author  : Sean Ryan
// Company : BagPipes

//! Root application struct — owns shared state and drives the UI each frame.

use std::sync::{Arc, Mutex, RwLock};

use egui::Context;
use serde::{Deserialize, Serialize};

use crate::{
    collector, fps_collector, ping_collector,
    models::{FpsSnapshot, HudMode, MetricHistory, PingSnapshot, SystemSnapshot, HISTORY_LEN},
    theme::{Theme, ThemeId},
    ui,
};

/// `None` when `APPDATA` is unset: settings then live for the session only. Never `.`, which
/// would write into the install folder (vault Rust-Desktop-Standards § checklist).
pub(crate) fn config_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|d| {
        std::path::PathBuf::from(d).join(crate::logging::APP_DIR).join("config.json")
    })
}

/// Where settings lived until 2026-10-28, beside logs under a different name (`BS…`).
fn legacy_config_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA")
        .map(|d| std::path::PathBuf::from(d).join("BCComputerMonitor").join("config.json"))
}

/// Moves the legacy config over `path`, then renames it to `config.json.migrated` so it never
/// runs twice. The legacy file wins over anything already at `path`: a pre-rename build left a
/// stale config there that nothing has read since June 2026. Returns whether it moved a file.
fn migrate_config(legacy: &std::path::Path, path: &std::path::Path) -> std::io::Result<bool> {
    let contents = match std::fs::read_to_string(legacy) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    write_atomic(path, &contents)?;
    let mut done = legacy.as_os_str().to_os_string();
    done.push(".migrated");
    // If it can't be renamed it must still go: a second run would copy it over newer edits.
    if let Err(e) = std::fs::rename(legacy, done) {
        std::fs::remove_file(legacy).map_err(|_| e)?;
    }
    Ok(true)
}

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Writes via a flushed temp file and a rename, so a full disk, a kill or a power cut leaves the
/// old file intact. `std::fs::write` truncates first. From vault Rust-Persistence-Patterns.md.
pub(crate) fn write_atomic(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }

    // Append a suffix, never `with_extension()`; pid + counter keep concurrent writers apart.
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(format!(
        ".tmp{}.{}",
        std::process::id(),
        TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let tmp = std::path::PathBuf::from(tmp_name);

    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(contents.as_bytes())?;
        f.sync_all()?;
    }
    // rename replaces the target on Windows; no remove-then-rename fallback (it deletes the good file).
    let result = std::fs::rename(&tmp, path);
    if result.is_err() { let _ = std::fs::remove_file(&tmp); }
    result
}

/// "theme_id: \"Jizo\" -> \"Washi\"" for each top-level key that differs; for the info log line.
fn describe_changes(before: Option<&str>, after: &str) -> String {
    let parse = |s: &str| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(s).ok();
    let (Some(old), Some(new)) = (before.and_then(parse), parse(after)) else {
        return "new file".into();
    };
    let changes: Vec<String> = new
        .iter()
        .filter(|(k, v)| old.get(*k) != Some(*v))
        .map(|(k, v)| match old.get(k) {
            Some(o) => format!("{k}: {o} -> {v}"),
            None => format!("{k}: {v}"),
        })
        .collect();
    if changes.is_empty() { "no changes".into() } else { changes.join(", ") }
}

/// Persisted user config — card visibility + window opacity + display mode.
///
/// A missing key takes its value from the hand-written `Default` (struct-level `serde(default)`),
/// so an old file, a first run and a reset agree, except for the two TOP flags below.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CardVisibility {
    pub show_fps:  bool,
    pub show_gpu:  bool,
    pub show_net:  bool,
    pub show_disk: bool,
    pub show_temp: bool,
    pub show_ping: bool,
    pub opacity: f32,
    pub compact_font_size: f32,
    #[serde(skip)]
    pub always_on_top: bool,
    #[serde(skip)]
    pub passthrough_mode: bool,
    /// Legacy (before 2026.1126.1): index into the DXGI adapter list. A non-zero value is honoured
    /// until the user picks again; 0 was the default, which on an Optimus laptop meant the
    /// integrated GPU, so it now means auto. See [`crate::models::resolve_adapter`].
    pub selected_gpu_index: usize,
    /// The GPU card's adapter by stable key (`vendor:device:subsys`); `None` = auto, the adapter
    /// with the most dedicated VRAM. Missing from old files = auto: the old default showed the
    /// wrong GPU, so the corrected behaviour wins (Rust-Persistence-Patterns § An added field's default).
    pub gpu_adapter: Option<String>,
    /// Bandwidth cap in Megabits/sec — sets 100% on the NET fill bar and health colours.
    pub net_cap_mbps: f32,
    pub theme_id: ThemeId,
    pub ping_target: String,
    /// How much each card draws. Missing = `Full`, the layout before modes existed. Lenient: an
    /// unknown value (a mode a newer build added) falls back to `Full` and keeps the rest of the file.
    #[serde(deserialize_with = "lenient")]
    pub hud_mode: HudMode,
    /// Off when missing from an existing config.json, so an upgrade doesn't grow the window;
    /// a first run and a reset get them on through `Default`. The field-level `serde(default)`
    /// overrides the struct-level one on purpose: a recorded outlier from the vault's
    /// one-source-of-defaults rule (project note § Accepted outliers).
    #[serde(default)]
    pub show_top_cpu: bool,
    #[serde(default)]
    pub show_top_mem: bool,
    /// Set when config.json exists but could not be read at launch (a sharing violation, an AV
    /// scanner). Its bytes are intact, so nothing saves over it this session; a reset keeps it.
    #[serde(skip)]
    pub read_only: bool,
}

/// Number of optional cards — one animation slot each, in [`CardVisibility::shown`] order.
pub const N_OPTIONAL: usize = 8;

/// Repaint delay for ambient effects (warn/crit pulse, armed passthrough). egui subtracts a
/// predicted frame time (~16 ms) from any `request_repaint_after`, so a short delay here
/// becomes a repaint every vsync — a 33 ms pulse cost ~60 fps of full redraws.
pub const AMBIENT_REPAINT: std::time::Duration = std::time::Duration::from_millis(100);

/// Shortest gap between two frames of one viewport (60 fps). eframe redraws once per input event
/// and vsync did not cap it: moving the mouse over the window drew 191 frames/s on a 144 Hz
/// display (297 with a 1000 Hz mouse) at ~3 ms of CPU each, half a core (2026-10-28).
pub const MIN_FRAME: std::time::Duration = std::time::Duration::from_micros(16_667);

/// Call first in the root viewport's frame: sleeps out the rest of [`MIN_FRAME`] since its
/// previous frame. Input queued meanwhile arrives together in the next frame.
///
/// Not in the Settings viewport: sleeping there while the mouse moved over it kept winit's queue
/// busy, so the main window's timed repaint never fired and the cards froze for 7 s (measured
/// 2026-10-28). Unpaced, hovering Settings costs ~1/3 of a core while the mouse moves.
pub fn pace_frame(ctx: &Context) {
    let id = egui::Id::unique("frame_pacer").with(ctx.viewport_id());
    if let Some(last) = ctx.data(|d| d.get_temp::<std::time::Instant>(id)) {
        let since = last.elapsed();
        if since < MIN_FRAME {
            std::thread::sleep(MIN_FRAME - since);
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, std::time::Instant::now()));
}

impl CardVisibility {
    /// Visibility of the optional cards by slot:
    /// [fps, gpu, net, disk, temp, ping, top_cpu, top_mem].
    pub fn shown(&self) -> [bool; N_OPTIONAL] {
        [
            self.show_fps, self.show_gpu, self.show_net, self.show_disk,
            self.show_temp, self.show_ping, self.show_top_cpu, self.show_top_mem,
        ]
    }
}

/// Per-card collapse animation state for the optional cards, slotted as [`CardVisibility::shown`].
pub struct CardAnim {
    /// Visual scale: 0.0 = fully collapsed/hidden, 1.0 = fully shown.
    pub scale:  [f32; N_OPTIONAL],
    /// Last measured card content height (px, excluding item_spacing) — used as
    /// the collapse target so surrounding cards slide smoothly as this one shrinks.
    pub height: [f32; N_OPTIONAL],
}

impl CardAnim {
    fn new(vis: &CardVisibility) -> Self {
        Self {
            scale: vis.shown().map(|s| if s { 1.0 } else { 0.0 }),
            height: [95.0; N_OPTIONAL],
        }
    }
}

impl Default for CardVisibility {
    fn default() -> Self {
        Self {
            show_fps: true, show_gpu: true, show_net: true,
            show_disk: true, show_temp: true, show_ping: true,
            opacity: 1.0,
            compact_font_size: 22.0,
            always_on_top: false,
            passthrough_mode: false,
            selected_gpu_index: 0,
            gpu_adapter: None,
            net_cap_mbps: 1000.0,
            theme_id: ThemeId::default(),
            ping_target: "1.1.1.1".into(),
            hud_mode: HudMode::Full,
            show_top_cpu: true,
            show_top_mem: true,
            read_only: false,
        }
    }
}

/// For an enum field: a value this build doesn't know becomes the default, logged, instead of
/// failing the whole file (vault Rust-Persistence-Patterns § `#[serde(default)]` does not protect
/// against an unknown enum value).
fn lenient<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let raw = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(raw.clone()).unwrap_or_else(|e| {
        log::warn!("unrecognised setting value {raw} replaced by its default: {e}");
        T::default()
    }))
}

/// Renames a config that failed to parse to `<name>.corrupt-<stamp>[-n]`, never over an
/// earlier one, so the next save can't destroy the only copy of the user's settings.
fn quarantine(path: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    let stamp = jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S");
    let mut n = 0u32;
    loop {
        let mut name = path.as_os_str().to_os_string();
        name.push(format!(".corrupt-{stamp}"));
        if n > 0 { name.push(format!("-{n}")); }
        let target = std::path::PathBuf::from(name);
        // rename replaces an existing file on Windows, so check first.
        if !target.exists() {
            std::fs::rename(path, &target)?;
            return Ok(target);
        }
        n += 1;
    }
}

impl CardVisibility {
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            log::warn!("APPDATA is not set; using default settings for this session");
            return Self::default();
        };
        let mut read_from = path.clone();
        if let Some(legacy) = legacy_config_path() {
            match migrate_config(&legacy, &path) {
                Ok(true) => log::info!("settings moved from {} to {}", legacy.display(), path.display()),
                Ok(false) => {}
                Err(e) => {
                    // Read the old file this session rather than lose the user's settings.
                    log::warn!("could not move settings from {}: {e}; reading them there", legacy.display());
                    if legacy.exists() {
                        read_from = legacy;
                    }
                }
            }
        }
        Self::load_from(&read_from)
    }

    /// Missing: defaults, saved normally (first run). Unreadable: defaults, and `read_only` so the
    /// intact file is never written over. Corrupt: quarantined first, then defaults that save.
    /// (Vault Rust-Persistence-Patterns § A config file you could not read.)
    fn load_from(path: &std::path::Path) -> Self {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                log::warn!(
                    "could not read {}: {e}; using defaults, and not saving settings this session so the file is kept",
                    path.display()
                );
                return Self { read_only: true, ..Self::default() };
            }
        };
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            // serde's message carries the line and column.
            Err(e) => match quarantine(path) {
                Ok(moved) => {
                    log::warn!(
                        "{} is not valid settings ({e}); moved it to {} and using defaults",
                        path.display(),
                        moved.display()
                    );
                    Self::default()
                }
                Err(qe) => {
                    log::warn!(
                        "{} is not valid settings ({e}) and could not be moved aside ({qe}); using defaults without saving this session",
                        path.display()
                    );
                    Self { read_only: true, ..Self::default() }
                }
            },
        }
    }

    pub fn save(&self) {
        let Some(path) = config_path() else {
            log::warn!("APPDATA is not set; settings not saved");
            return;
        };
        self.save_to(&path);
    }

    fn save_to(&self, path: &std::path::Path) {
        if self.read_only {
            log::warn!("settings not saved: {} could not be read at launch, so it is left as it was", path.display());
            return;
        }
        let json = match serde_json::to_string_pretty(self) {
            Ok(j) => j,
            Err(e) => {
                log::warn!("could not serialise settings: {e}");
                return;
            }
        };
        let before = std::fs::read_to_string(path).ok();
        match write_atomic(path, &json) {
            Ok(()) => log::info!("settings saved: {}", describe_changes(before.as_deref(), &json)),
            Err(e) => log::warn!("could not save settings to {}: {e}", path.display()),
        }
    }
}

pub struct MonitorApp {
    snapshot: Arc<RwLock<SystemSnapshot>>,
    pub fps:  Arc<RwLock<FpsSnapshot>>,
    pub ping: Arc<RwLock<PingSnapshot>>,
    pub ping_target_shared: Arc<RwLock<String>>,
    pub theme: Theme,

    pub hist_cpu: MetricHistory,
    pub hist_mem: MetricHistory,
    pub hist_rx:       MetricHistory,
    pub hist_gpu:      MetricHistory,
    pub hist_fps:      MetricHistory,
    pub hist_temp_cpu: MetricHistory,
    pub hist_disk:     MetricHistory,
    pub hist_ping:     MetricHistory,

    last_tick: std::time::Instant,
    first_tick: bool,
    pub show_about: bool,
    pub card_vis: Arc<Mutex<CardVisibility>>,
    hwnd: Option<isize>,
    applied_opacity: f32,
    opacity_startup_frames: u8,
    prev_always_on_top: bool,
    prev_passthrough_mode: bool,
    pub passthrough_active: bool,
    pub prev_show_about: bool,
    pub is_elevated: bool,

    /// Per-card collapse/expand animation (height squish).
    pub card_anim: CardAnim,
    /// Tracks which optional cards were shown last frame so we can snap the
    /// window height whenever a card is added or removed.
    prev_shown_cards: [bool; N_OPTIONAL],
    /// Tracks the compact font size so a window resize fires when the slider moves.
    prev_compact_font_size: f32,
    prev_hud_mode: HudMode,
    /// True on the very first frame — fires the initial window size snap.
    startup_resize_pending: bool,
    prev_theme_id: ThemeId,
    /// Frames drawn since the last history tick — logged at debug to watch the repaint rate.
    frames_since_tick: u32,
    /// Of those, frames drawn while a card animated, and frames with mouse/keyboard input.
    frames_anim: u32,
    frames_input: u32,

    /// Session-high watermarks — reset on app restart, used for peak ticks in compact mode.
    pub peak_cpu:    f32,
    pub peak_mem:    f32,
    pub peak_gpu:    f32,
    pub peak_disk:   f32,
    pub peak_temp:   f32,
    /// Session-peak download in bytes/sec — converted to % of cap at render time.
    pub peak_net_rx: f32,

    #[cfg(windows)]
    tray: Option<crate::tray::TrayHandle>,
    /// Last tooltip pushed to the tray icon — avoids a Shell_NotifyIcon call per frame.
    #[cfg(windows)]
    last_tray_tip: String,
    /// eframe's saved window geometry from when the window was last not minimized. See [`keep_window`].
    last_window: Option<String>,
}

/// Where eframe's `persistence` keeps the window's position and size.
const WINDOW_KEY: &str = "window";

/// Window width on a first run, and when the saved one is a minimized window's.
pub const START_WIDTH: f32 = 350.0;

/// Whether eframe saved this geometry while the window was minimized. Windows parks a minimized
/// window at (-32000, -32000), and this frameless one then measures about 160 x 27 points: wider than
/// the minimum width, so the size alone doesn't give it away.
fn is_minimized_window(saved: &str) -> bool {
    saved.contains("x:-32000")
}

/// eframe saves the geometry even while minimized, and the next launch would open a sliver in a screen
/// corner. Puts the last good one back; `last` follows every save made while not minimized.
fn keep_window(storage: &mut dyn eframe::Storage, last: &mut Option<String>) {
    let Some(saved) = storage.get_string(WINDOW_KEY) else { return };
    if !is_minimized_window(&saved) {
        *last = Some(saved);
    } else if let Some(good) = last {
        storage.set_string(WINDOW_KEY, good.clone());
    }
}

impl MonitorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Read once: a second load would find a quarantined file gone and get plain defaults.
        let vis_init = CardVisibility::load();
        let initial_theme_id = vis_init.theme_id;
        let theme = Theme::from_id(initial_theme_id);
        theme.apply(&cc.egui_ctx);

        let snapshot = Arc::new(RwLock::new(SystemSnapshot::default()));

        let fps = Arc::new(RwLock::new(FpsSnapshot::default()));
        fps_collector::start(Arc::clone(&fps));

        let ping = Arc::new(RwLock::new(PingSnapshot::default()));

        let ping_target_shared = Arc::new(RwLock::new(vis_init.ping_target.clone()));
        ping_collector::start(Arc::clone(&ping), Arc::clone(&ping_target_shared));
        let card_anim_init  = CardAnim::new(&vis_init);
        let prev_shown_init = vis_init.shown();
        log::info!(
            "monitor started: elevated={}, theme {}, {} of {N_OPTIONAL} optional cards shown",
            check_elevated(),
            vis_init.theme_id.label(),
            prev_shown_init.iter().filter(|&&s| s).count()
        );
        let prev_font_size_init = vis_init.compact_font_size;
        let vis_init_mode = vis_init.hud_mode;

        // Create card_vis Arc before starting the collector so it can read the selected GPU.
        let card_vis_arc = Arc::new(Mutex::new(vis_init));
        collector::start(Arc::clone(&snapshot), Arc::clone(&card_vis_arc));

        let last_window = cc
            .storage
            .and_then(|s| s.get_string(WINDOW_KEY))
            .filter(|w| !is_minimized_window(w));

        Self {
            snapshot,
            fps,
            ping,
            ping_target_shared,
            theme,
            hist_cpu: MetricHistory::new(HISTORY_LEN),
            hist_mem: MetricHistory::new(HISTORY_LEN),
            hist_rx:       MetricHistory::new(HISTORY_LEN),
            hist_gpu:      MetricHistory::new(HISTORY_LEN),
            hist_fps:      MetricHistory::new(HISTORY_LEN),
            hist_temp_cpu: MetricHistory::new(HISTORY_LEN),
            hist_disk:     MetricHistory::new(HISTORY_LEN),
            hist_ping:     MetricHistory::new(HISTORY_LEN),
            // Subtract one interval so the first tick fires immediately on first frame
            last_tick: std::time::Instant::now()
                .checked_sub(crate::collector::INTERVAL)
                .unwrap_or_else(std::time::Instant::now),
            first_tick: true,
            show_about: false,
            card_vis: card_vis_arc,
            hwnd: None,
            applied_opacity: -1.0, // force first-frame application
            opacity_startup_frames: 0,
            prev_always_on_top: false,
            prev_passthrough_mode: false,
            passthrough_active: false,
            prev_show_about: false,
            is_elevated: check_elevated(),
            card_anim: card_anim_init,
            prev_shown_cards: prev_shown_init,
            prev_compact_font_size: prev_font_size_init,
            prev_hud_mode: vis_init_mode,
            startup_resize_pending: true,
            prev_theme_id: initial_theme_id,
            frames_since_tick: 0,
            frames_anim: 0,
            frames_input: 0,
            peak_cpu:    0.0,
            peak_mem:    0.0,
            peak_gpu:    0.0,
            peak_disk:   0.0,
            peak_temp:   0.0,
            peak_net_rx: 0.0,
            #[cfg(windows)]
            tray: crate::tray::TrayHandle::build(&cc.egui_ctx),
            #[cfg(windows)]
            last_tray_tip: String::new(),
            last_window,
        }
    }

    fn tick_histories(&mut self, snap: &SystemSnapshot, fps_snap: &FpsSnapshot, ping_snap: &PingSnapshot) {
        let is_first = self.first_tick;
        if is_first { self.first_tick = false; }

        // Every history gets exactly one sample per tick so all sparklines share
        // the same 2 s timebase; missing readings push 0 instead of being skipped.
        let n = if is_first { HISTORY_LEN } else { 1 };
        for _ in 0..n {
            self.hist_cpu.push(snap.cpu.total_usage);
            self.hist_mem.push(snap.memory.usage_percent());
            self.hist_rx.push(snap.network.total_rx_bps as f32);
            self.hist_gpu.push(snap.gpu.utilization_percent.unwrap_or(0.0));
            self.hist_fps.push(if fps_snap.active { fps_snap.fps } else { 0.0 });
            self.hist_temp_cpu.push(snap.temps.cpu_celsius.unwrap_or(0.0));
            self.hist_disk.push(snap.system_disk().map(|d| d.usage_percent()).unwrap_or(0.0));
            // Ping timeouts peg the 0–200 ms gauge ceiling so they read as spikes,
            // not as excellent latency.
            let ping_val = if ping_snap.sample_count == 0 {
                0.0
            } else {
                ping_snap.latency_ms.map(|ms| ms as f32).unwrap_or(200.0)
            };
            self.hist_ping.push(ping_val);
        }

        // Update session peaks
        self.peak_cpu    = self.peak_cpu.max(snap.cpu.total_usage);
        self.peak_mem    = self.peak_mem.max(snap.memory.usage_percent());
        self.peak_net_rx = self.peak_net_rx.max(snap.network.total_rx_bps as f32);
        if let Some(u) = snap.gpu.utilization_percent { self.peak_gpu  = self.peak_gpu.max(u); }
        if let Some(d) = snap.system_disk()           { self.peak_disk = self.peak_disk.max(d.usage_percent()); }
        if let Some(t) = snap.temps.cpu_celsius       { self.peak_temp = self.peak_temp.max(t); }
    }

    /// Updates the live tray tooltip and acts on Show / Exit.
    #[cfg(windows)]
    fn poll_tray(&mut self, ctx: &Context) {
        let Some(tray) = &self.tray else { return };
        let tip = self.snapshot.read().map(|snap| {
            format!("CPU {:.0}%{}",
                snap.cpu.total_usage,
                snap.gpu.utilization_percent
                    .filter(|_| snap.gpu.available)
                    .map(|g| format!("  ·  GPU {:.0}%", g))
                    .unwrap_or_default(),
            )
        }).unwrap_or_default();
        if tip != self.last_tray_tip {
            tray.set_tooltip(&tip);
            self.last_tray_tip = tip;
        }
        while let Ok(cmd) = tray.rx.try_recv() {
            match cmd {
                crate::tray::TrayCmd::ShowWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                crate::tray::TrayCmd::Exit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    /// Advance card-collapse animations.
    pub fn advance_card_anims(&mut self, dt: f32, vis: &CardVisibility) {
        const CARD_SPD: f32 = 5.0;  // 200 ms full collapse/expand
        let step = dt * CARD_SPD;
        for (i, &show) in vis.shown().iter().enumerate() {
            move_toward(&mut self.card_anim.scale[i], if show { 1.0 } else { 0.0 }, step);
        }
    }
}

/// Move `val` toward `target` by at most `step`, clamping at target.
fn move_toward(val: &mut f32, target: f32, step: f32) {
    let diff = target - *val;
    if diff.abs() <= step { *val = target; } else { *val += diff.signum() * step; }
}

/// Compute the window height that exactly fits the compact layout for the given config.
///
/// Formula: titlebar(36) + panel_margins(24) + n_cards × row_height + (n_cards−1) × item_spacing
/// where row_height = [`HudMode::row_height`] + frame_overhead(14).
fn compact_window_height(vis: &CardVisibility) -> f32 {
    let n_optional = vis.shown()
        .iter()
        .filter(|&&x| x)
        .count();
    let n = 2 + n_optional;  // CPU + MEM always shown
    // frame overhead: inner_margin(10) + outer(4) = 14. Every Full card has a sub-line.
    let row_h = vis.hud_mode.row_height(vis.compact_font_size, true) + 14.0;
    let content_h = n as f32 * row_h + (n.saturating_sub(1)) as f32 * 2.0;
    36.0 + 24.0 + content_h  // titlebar + panel inner_margins + content
}


#[cfg(windows)]
fn ctrl_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    const VK_CONTROL: i32 = 0x11;
    unsafe { (GetAsyncKeyState(VK_CONTROL) as u16) & 0x8000 != 0 }
}

#[cfg(not(windows))]
fn ctrl_held() -> bool { false }

#[cfg(windows)]
fn get_main_hwnd() -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::PCWSTR;
    let title: Vec<u16> = "BS Computer Monitor\0".encode_utf16().collect();
    let hwnd = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) };
    if hwnd.0 != 0 { Some(hwnd.0) } else { None }
}

#[cfg(not(windows))]
fn get_main_hwnd() -> Option<isize> { None }

#[cfg(windows)]
fn apply_window_opacity(hwnd: isize, opacity: f32) {
    use windows::Win32::Foundation::{COLORREF, HWND};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetLayeredWindowAttributes,
        GWL_EXSTYLE, LWA_ALPHA, WS_EX_LAYERED,
    };
    let hwnd = HWND(hwnd);
    let alpha = (opacity.clamp(0.15, 1.0) * 255.0).round() as u8;
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style | WS_EX_LAYERED.0 as isize);
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
    }
}

#[cfg(not(windows))]
fn apply_window_opacity(_hwnd: isize, _opacity: f32) {}

#[cfg(windows)]
fn check_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        ).is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
fn check_elevated() -> bool { true }

impl eframe::App for MonitorApp {
    /// Runs before every `ui`, and alone while the window is minimized (eframe 0.38), so whatever must
    /// keep working then lives here: the tray and the histories.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // The idle rate, and what keeps this running while minimized. `ui` asks for more when it needs it.
        ctx.request_repaint_after(std::time::Duration::from_millis(500));

        #[cfg(windows)]
        self.poll_tray(ctx);

        // Gate history pushes to match the background collector interval
        if self.last_tick.elapsed() >= crate::collector::INTERVAL {
            // What drove the rate: an animation, input, or the Settings viewport being open.
            log::debug!(
                "ui: {:.1} frames/s ({} animating, {} with input, settings {})",
                self.frames_since_tick as f32 / self.last_tick.elapsed().as_secs_f32(),
                self.frames_anim,
                self.frames_input,
                if self.show_about { "open" } else { "closed" }
            );
            self.frames_since_tick = 0;
            self.frames_anim = 0;
            self.frames_input = 0;
            let snap = self.snapshot.read().map(|g| g.clone()).unwrap_or_default();
            let fps_snap = self.fps.read().map(|g| g.clone()).unwrap_or_default();
            let ping_snap = self.ping.read().map(|g| g.clone()).unwrap_or_default();
            self.tick_histories(&snap, &fps_snap, &ping_snap);
            self.last_tick = std::time::Instant::now();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        pace_frame(ctx);
        // Clone card_vis once; use vis_snap for all read-only accesses this frame.
        let vis_snap = self.card_vis.lock().map(|v| v.clone()).unwrap_or_default();

        // Sync ping target into the shared Arc so the ping thread picks up changes.
        if let Ok(mut t) = self.ping_target_shared.write() {
            if *t != vis_snap.ping_target {
                *t = vis_snap.ping_target.clone();
            }
        }

        // Repaint at 60 fps only while card animations are running. Armed passthrough mode
        // polls the Ctrl key every ~100 ms. Otherwise the 500 ms set in `logic` is plenty for stats.
        let any_anim = self.card_anim.scale.iter().any(|&s| s > 0.001 && s < 0.999);
        if any_anim {
            ctx.request_repaint();
        } else if vis_snap.passthrough_mode {
            ctx.request_repaint_after(AMBIENT_REPAINT);
        }

        // Find the main window HWND once (FindWindowW is reliable on Windows)
        if self.hwnd.is_none() {
            self.hwnd = get_main_hwnd();
        }

        // Passthrough and pin-on-top are coupled: one implies the other.
        let passthrough_mode = vis_snap.passthrough_mode;
        if passthrough_mode != self.prev_passthrough_mode {
            if let Ok(mut v) = self.card_vis.lock() {
                v.always_on_top = passthrough_mode;
            }
        }
        self.prev_passthrough_mode = passthrough_mode;

        // Send WindowLevel command when always_on_top changes; also reset opacity state
        // because SetWindowPos (called by winit) can strip WS_EX_LAYERED.
        let always_on_top = vis_snap.always_on_top;
        if always_on_top != self.prev_always_on_top {
            self.prev_always_on_top = always_on_top;
            self.applied_opacity = -1.0;
            self.opacity_startup_frames = 0;
            let level = if always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
            // Keep the settings window at the same level if it is open
            if self.show_about {
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("about_viewport"),
                    egui::ViewportCommand::WindowLevel(level),
                );
            }
        }

        let target_opacity = vis_snap.opacity;
        if let Some(hwnd) = self.hwnd {
            // Re-apply for the first 10 frames (handles window-show timing on startup)
            // and whenever the value actually changes.
            let startup = self.opacity_startup_frames < 10;
            let changed = (target_opacity - self.applied_opacity).abs() > 0.001;
            if startup || changed {
                apply_window_opacity(hwnd, target_opacity);
                self.applied_opacity = target_opacity;
            }
            if self.opacity_startup_frames < 10 {
                self.opacity_startup_frames += 1;
            }
        }

        // Re-apply egui style when the user switches theme.
        if vis_snap.theme_id != self.prev_theme_id {
            self.prev_theme_id = vis_snap.theme_id;
            self.theme = Theme::from_id(vis_snap.theme_id);
            self.theme.apply(ctx);
        }

        // First frame: set min size and snap window to compact height.
        if self.startup_resize_pending {
            self.startup_resize_pending = false;
            // 100, not 200: Minimal with two cards, or Full with only CPU + MEM, is shorter than 200.
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(110.0, 100.0)));
            // `None`: a first run, or a file an older build saved while minimized, whose width is a sliver.
            let cur_w = ctx.input(|i| i.viewport().inner_rect)
                .filter(|_| self.last_window.is_some())
                .map_or(START_WIDTH, |r| r.width());
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                egui::vec2(cur_w, compact_window_height(&vis_snap)),
            ));
        }

        // Snap height when individual cards are toggled.
        let cur_shown = vis_snap.shown();
        if cur_shown != self.prev_shown_cards {
            self.prev_shown_cards = cur_shown;
            let cur_w = ctx.input(|i| i.viewport().inner_rect)
                .map(|r| r.width()).unwrap_or(350.0);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                egui::vec2(cur_w, compact_window_height(&vis_snap)),
            ));
        }

        // Snap height when the font-size slider moves or the HUD mode changes.
        if (vis_snap.compact_font_size - self.prev_compact_font_size).abs() > 0.1
            || vis_snap.hud_mode != self.prev_hud_mode
        {
            self.prev_compact_font_size = vis_snap.compact_font_size;
            self.prev_hud_mode = vis_snap.hud_mode;
            let cur_w = ctx.input(|i| i.viewport().inner_rect)
                .map(|r| r.width()).unwrap_or(350.0);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                egui::vec2(cur_w, compact_window_height(&vis_snap)),
            ));
        }

        // Passthrough (game overlay): armed via config, Ctrl held → temporarily interactive
        let passthrough_armed = vis_snap.passthrough_mode;
        let want_passthrough = passthrough_armed && !ctrl_held();
        if want_passthrough != self.passthrough_active {
            self.passthrough_active = want_passthrough;
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(want_passthrough));
        }

        let snap = self.snapshot.read().map(|g| g.clone()).unwrap_or_default();
        let fps_snap = self.fps.read().map(|g| g.clone()).unwrap_or_default();
        let ping_snap = self.ping.read().map(|g| g.clone()).unwrap_or_default();

        // Counted here, logged and reset by the history tick in `logic`.
        self.frames_since_tick += 1;
        self.frames_anim += u32::from(any_anim);
        self.frames_input += u32::from(ctx.input(|i| !i.events.is_empty() || i.pointer.is_moving()));

        let dt = ctx.input(|i| i.unstable_dt).min(0.05);
        self.advance_card_anims(dt, &vis_snap);

        ui::draw(self, ui, frame, &snap, &fps_snap, &ping_snap);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        keep_window(storage, &mut self.last_window);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Stop the ETW trace session — it is a kernel object that outlives the process.
        crate::fps_collector::shutdown();
        log::info!("exiting cleanly");
        crate::logging::clear_session_marker();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MemStorage(std::collections::HashMap<String, String>);
    impl eframe::Storage for MemStorage {
        fn get_string(&self, key: &str) -> Option<String> { self.0.get(key).cloned() }
        fn set_string(&mut self, key: &str, value: String) { self.0.insert(key.into(), value); }
        fn remove_string(&mut self, key: &str) { self.0.remove(key); }
        fn flush(&mut self) {}
    }

    /// Both strings are what eframe 0.38 wrote for this window.
    #[test]
    fn closing_while_minimized_keeps_the_last_window_geometry() {
        use eframe::Storage as _;
        const GOOD: &str = "(normal_geometry:(outer_position_pixels:Some((x:205.0,y:108.0)),scale_factor:1.25,inner_size_points:(x:205.6,y:498.4)),fullscreen:false,maximized:false)";
        const MINIMIZED: &str = "(normal_geometry:(outer_position_pixels:Some((x:-32000.0,y:-32000.0)),scale_factor:1.25,inner_size_points:(x:159.2,y:27.2)),fullscreen:false,maximized:false)";
        let mut storage = MemStorage::default();
        let mut last = None;

        storage.set_string(WINDOW_KEY, GOOD.into());
        keep_window(&mut storage, &mut last);
        assert_eq!(last.as_deref(), Some(GOOD));

        storage.set_string(WINDOW_KEY, MINIMIZED.into());
        keep_window(&mut storage, &mut last);
        assert_eq!(storage.get_string(WINDOW_KEY).as_deref(), Some(GOOD));
        assert_eq!(last.as_deref(), Some(GOOD));
    }

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("bscm-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn ambient_repaint_stays_well_above_a_frame() {
        // egui takes ~one 60 Hz frame off the delay; what remains must still be several
        // frames, or the window redraws at vsync rate while a card pulses.
        let frame = std::time::Duration::from_secs_f32(1.0 / 60.0);
        assert!(AMBIENT_REPAINT.saturating_sub(frame) >= frame * 4);
    }

    #[test]
    fn back_to_back_frames_are_paced_but_ambient_ones_are_not() {
        let ctx = Context::default();
        pace_frame(&ctx);
        let t = std::time::Instant::now();
        pace_frame(&ctx);
        assert!(t.elapsed() >= MIN_FRAME * 9 / 10, "second frame came after {:?}", t.elapsed());
        // An ambient frame is already further apart than MIN_FRAME, so it never sleeps.
        assert!(AMBIENT_REPAINT.saturating_sub(MIN_FRAME) > MIN_FRAME);
    }

    #[test]
    fn write_atomic_replaces_the_file_and_leaves_no_temp() {
        let dir = scratch_dir("atomic");
        let path = dir.join("config.json");
        write_atomic(&path, "one").unwrap();
        write_atomic(&path, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "temp file left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migration_replaces_the_stale_config_and_runs_once() {
        let dir = scratch_dir("migrate");
        let legacy = dir.join("BCComputerMonitor").join("config.json");
        let path = dir.join("BSComputerMonitor").join("config.json");
        write_atomic(&legacy, "live").unwrap();
        write_atomic(&path, "stale from June").unwrap();

        assert!(migrate_config(&legacy, &path).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "live");
        assert!(!legacy.exists());
        assert!(legacy.with_file_name("config.json.migrated").exists(), "kept as a backup");

        write_atomic(&path, "edited after the move").unwrap();
        assert!(!migrate_config(&legacy, &path).unwrap(), "second run is a no-op");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "edited after the move");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_atomic_failure_keeps_the_original() {
        let dir = scratch_dir("atomic-fail");
        let path = dir.join("config.json");
        write_atomic(&path, "good").unwrap();
        // A directory where the target should be: the rename must fail, not delete anything.
        let blocked = dir.join("blocked");
        std::fs::create_dir_all(blocked.join("x")).unwrap();
        assert!(write_atomic(&blocked, "bad").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "good");
        assert!(blocked.join("x").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn describe_changes_names_only_what_changed() {
        let before = r#"{"theme_id":"Jizo","opacity":0.95}"#;
        let after = r#"{"theme_id":"Washi","opacity":0.95,"show_top_cpu":true}"#;
        assert_eq!(
            describe_changes(Some(before), after),
            // serde_json's Map sorts keys (no preserve_order feature).
            r#"show_top_cpu: true, theme_id: "Jizo" -> "Washi""#
        );
        assert_eq!(describe_changes(Some(after), after), "no changes");
        assert_eq!(describe_changes(None, after), "new file");
    }

    #[test]
    fn top_cards_stay_off_for_an_existing_config_but_on_for_a_first_run() {
        let old: CardVisibility = serde_json::from_str(
            r#"{"show_fps":true,"show_gpu":true,"show_net":true,"show_disk":true,"show_temp":true}"#,
        )
        .unwrap();
        assert!(!old.show_top_cpu && !old.show_top_mem);
        let fresh = CardVisibility::default();
        assert!(fresh.show_top_cpu && fresh.show_top_mem);
    }

    #[test]
    fn an_empty_config_matches_default_except_the_top_cards() {
        let parsed: CardVisibility = serde_json::from_str("{}").unwrap();
        let expected = CardVisibility { show_top_cpu: false, show_top_mem: false, ..CardVisibility::default() };
        assert_eq!(
            serde_json::to_value(&parsed).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
    }

    #[test]
    fn a_config_missing_a_card_flag_keeps_its_other_settings() {
        let vis: CardVisibility =
            serde_json::from_str(r#"{"show_gpu":false,"theme_id":"Washi","opacity":0.5}"#).unwrap();
        assert!(vis.show_fps, "missing key takes Default");
        assert!(!vis.show_gpu);
        assert!(vis.theme_id == ThemeId::Washi);
        assert_eq!(vis.opacity, 0.5);
    }

    #[test]
    fn a_missing_config_loads_defaults_and_saves() {
        let dir = scratch_dir("load-missing");
        let path = dir.join("config.json");
        let vis = CardVisibility::load_from(&path);
        assert!(!vis.read_only);
        vis.save_to(&path);
        assert!(path.exists(), "first run must be able to save");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_config_is_quarantined_before_defaults_save_over_it() {
        let dir = scratch_dir("load-corrupt");
        let path = dir.join("config.json");
        for _ in 0..2 {
            write_atomic(&path, "{not json").unwrap();
            let vis = CardVisibility::load_from(&path);
            assert!(!vis.read_only, "a corrupt file may be repaired by the next save");
            assert!(!path.exists(), "moved aside");
        }
        let kept: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(kept.len(), 2, "a second quarantine in the same second must not overwrite the first");
        for k in &kept {
            assert!(k.file_name().unwrap().to_string_lossy().starts_with("config.json.corrupt-"));
            assert_eq!(std::fs::read_to_string(k).unwrap(), "{not json");
        }
        CardVisibility::default().save_to(&path);
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unknown_hud_mode_keeps_the_rest_of_the_file() {
        let vis: CardVisibility =
            serde_json::from_str(r#"{"hud_mode":"Holographic","theme_id":"Washi"}"#).unwrap();
        assert_eq!(vis.hud_mode, HudMode::Full);
        assert!(vis.theme_id == ThemeId::Washi);
        let vis: CardVisibility = serde_json::from_str(r#"{"hud_mode":"Minimal"}"#).unwrap();
        assert_eq!(vis.hud_mode, HudMode::Minimal);
    }

    #[test]
    fn the_window_fits_every_mode_and_full_is_unchanged() {
        let mut vis = CardVisibility { compact_font_size: 22.0, ..CardVisibility::default() };
        // 10 cards at 22 pt, the formula from before modes existed: (22+15).max(38)+14 = 52.
        assert_eq!(compact_window_height(&vis), 36.0 + 24.0 + 10.0 * 52.0 + 9.0 * 2.0);
        vis.hud_mode = HudMode::Compact;
        let compact = compact_window_height(&vis);
        vis.hud_mode = HudMode::Minimal;
        let minimal = compact_window_height(&vis);
        assert!(minimal < compact && compact <= 36.0 + 24.0 + 10.0 * 52.0 + 9.0 * 2.0);
        assert_eq!(minimal, 36.0 + 24.0 + 10.0 * (28.0 + 14.0) + 9.0 * 2.0);
    }

    #[cfg(windows)]
    #[test]
    fn an_unreadable_config_is_never_written_over() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = scratch_dir("load-locked");
        let path = dir.join("config.json");
        write_atomic(&path, r#"{"theme_id":"Washi"}"#).unwrap();
        // share_mode(0): any other open fails with a sharing violation, as with an AV scanner.
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        let mut vis = CardVisibility::load_from(&path);
        drop(lock);
        assert!(vis.read_only);
        vis.theme_id = ThemeId::Jizo;
        vis.save_to(&path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"theme_id":"Washi"}"#);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
