// Author  : Sean Ryan <seanmryan@gmail.com>
// Company : BagPipes

//! Core data models shared between the collector and UI layers.
#![allow(dead_code)]

use std::collections::VecDeque;

pub const HISTORY_LEN: usize = 60; // 60 samples × 2 s = 2 minutes of history

// ── Snapshot ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct SystemSnapshot {
    pub cpu: CpuSnapshot,
    pub memory: MemorySnapshot,
    pub gpu: GpuSnapshot,
    pub disks: Vec<DiskSnapshot>,
    pub network: NetworkSnapshot,
    pub temps: TempSnapshot,
    /// Heaviest processes by CPU, grouped by name; empty while both TOP cards are hidden.
    pub top_cpu: Vec<ProcEntry>,
    /// Heaviest processes by working set, grouped by name.
    pub top_mem: Vec<ProcEntry>,
}

impl SystemSnapshot {
    /// The Windows drive (`%SystemDrive%`, normally C:), which is what the DISK card means; sysinfo's
    /// order puts whichever volume it found first. Falls back to the first disk.
    pub fn system_disk(&self) -> Option<&DiskSnapshot> {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        pick_system_disk(&self.disks, &drive)
    }
}

fn pick_system_disk<'a>(disks: &'a [DiskSnapshot], drive: &str) -> Option<&'a DiskSnapshot> {
    let drive = drive.trim_end_matches('\\');
    disks
        .iter()
        .find(|d| d.mount.trim_end_matches('\\').eq_ignore_ascii_case(drive))
        .or_else(|| disks.first())
}

// ── HUD mode ──────────────────────────────────────────────────────────────────

/// How much each card draws. Persisted as `hud_mode`; `Full` is the layout before modes existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum HudMode {
    /// Value, sub-line, fill bar and sparkline.
    #[default]
    Full,
    /// Value and fill bar.
    Compact,
    /// Value only, in short rows: the least screen over a game.
    Minimal,
}

impl HudMode {
    pub const ALL: [HudMode; 3] = [HudMode::Full, HudMode::Compact, HudMode::Minimal];

    pub fn label(self) -> &'static str {
        match self {
            HudMode::Full => "Full",
            HudMode::Compact => "Compact",
            HudMode::Minimal => "Minimal",
        }
    }

    pub fn next(self) -> HudMode {
        match self {
            HudMode::Full => HudMode::Compact,
            HudMode::Compact => HudMode::Minimal,
            HudMode::Minimal => HudMode::Full,
        }
    }

    pub fn shows_detail(self) -> bool { self == HudMode::Full }
    pub fn shows_bar(self) -> bool { self != HudMode::Minimal }

    /// Height of a card's content (inside its frame). The one formula both the card and the
    /// window snap use, so the window always fits the cards exactly.
    pub fn row_height(self, font_size: f32, has_sub: bool) -> f32 {
        const BAR_RESERVE: f32 = 7.0; // bar 3 + gap 4, reserved even without a bar
        match self {
            HudMode::Full => (font_size + 8.0 + BAR_RESERVE).max(if has_sub { 38.0 } else { 28.0 }),
            HudMode::Compact => (font_size + 8.0 + BAR_RESERVE).max(28.0),
            HudMode::Minimal => (font_size + 6.0).max(20.0),
        }
    }
}

// ── Processes ─────────────────────────────────────────────────────────────────

/// All running processes that share one executable name, summed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProcEntry {
    pub name: String,
    pub count: u32,
    /// Share of total CPU capacity (0–100), like Task Manager.
    pub cpu_pct: f32,
    /// Summed working set — counts shared pages once per process.
    pub mem_bytes: u64,
}

// ── CPU ───────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct CpuSnapshot {
    pub total_usage: f32,
    pub per_core: Vec<f32>,
    /// Base clock from sysinfo (on Windows it never changes with load).
    pub frequency_mhz: u64,
    /// Current clock, as Task Manager's "Speed": base × `% Processor Performance`. `None` when
    /// the PDH counter is missing; the card then labels the base clock as such.
    pub live_mhz: Option<u64>,
    pub logical_cores: usize,
    pub brand: String,
}

// ── Memory ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct MemorySnapshot {
    pub used_bytes: u64,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
}

impl MemorySnapshot {
    pub fn usage_percent(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        self.used_bytes as f32 / self.total_bytes as f32 * 100.0
    }
}

// ── GPU ───────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct GpuSnapshot {
    pub name: String,
    pub utilization_percent: Option<f32>,
    pub vram_used_bytes: u64,
    pub vram_total_bytes: u64,
    pub temperature_celsius: Option<f32>,
    pub available: bool,
    /// All hardware GPU adapters enumerated at startup (DXGI order).
    pub adapters: Vec<GpuAdapter>,
}

/// One hardware adapter as the settings picker sees it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GpuAdapter {
    pub name: String,
    /// `vendor:device:subsys` from `DXGI_ADAPTER_DESC1`: stable across boots and driver
    /// updates, unlike the LUID or the DXGI index (vault Windows-Capture-and-Audio § Display enumeration).
    pub key: String,
    pub dedicated_vram: u64,
}

/// The adapter auto mode shows: the one with the most dedicated VRAM, i.e. the discrete GPU on an
/// Optimus laptop, where DXGI index 0 is usually the integrated one. Ties keep the earlier index.
pub fn auto_adapter(adapters: &[GpuAdapter]) -> usize {
    adapters
        .iter()
        .enumerate()
        .fold((0, 0u64), |best, (i, a)| if a.dedicated_vram > best.1 { (i, a.dedicated_vram) } else { best })
        .0
}

/// Which adapter the GPU card follows: the saved key when that adapter is present, else a
/// non-zero legacy index (an explicit pick from before keys existed), else auto.
pub fn resolve_adapter(adapters: &[GpuAdapter], key: Option<&str>, legacy_index: usize) -> usize {
    if let Some(i) = key.and_then(|k| adapters.iter().position(|a| a.key == k)) {
        return i;
    }
    if key.is_none() && legacy_index > 0 && legacy_index < adapters.len() {
        return legacy_index;
    }
    auto_adapter(adapters)
}

impl GpuSnapshot {
    pub fn vram_usage_percent(&self) -> f32 {
        if self.vram_total_bytes == 0 {
            return 0.0;
        }
        self.vram_used_bytes as f32 / self.vram_total_bytes as f32 * 100.0
    }
}

// ── Disk ──────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct DiskSnapshot {
    pub name: String,
    pub mount: String,
    pub used_bytes: u64,
    pub total_bytes: u64,
    pub read_bps: u64,
    pub write_bps: u64,
}

impl DiskSnapshot {
    pub fn usage_percent(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        self.used_bytes as f32 / self.total_bytes as f32 * 100.0
    }
}

// ── Network ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct NetworkSnapshot {
    pub interfaces: Vec<NetInterface>,
    pub total_rx_bps: u64,
    pub total_tx_bps: u64,
}

#[derive(Debug, Clone, Default)]
pub struct NetInterface {
    pub name: String,
    pub rx_bps: u64,
    pub tx_bps: u64,
}

// ── Ping / connection quality ─────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct PingSnapshot {
    /// Round-trip time of the most recent ping; None = timeout or no data yet.
    pub latency_ms: Option<u32>,
    /// Rolling average over collected samples (ms).
    pub avg_ms: f32,
    /// Mean absolute deviation of successful pings — measures jitter (ms).
    pub jitter_ms: f32,
    /// Percentage of recent pings that timed out (0–100).
    pub loss_pct: f32,
    /// Number of samples collected so far (0 = warmup, not yet measured).
    pub sample_count: usize,
    /// True when ICMP is unavailable on this system (IcmpCreateFile failed) —
    /// the card shows "n/a" instead of waiting for samples forever.
    pub unavailable: bool,
}

// ── FPS ───────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct FpsSnapshot {
    /// Frames per second measured over the last ~1 second window.
    pub fps: f32,
    /// Title of the foreground window being captured.
    pub window_title: String,
    /// True when a capture session is actively running.
    pub active: bool,
    /// Frame rate of the slowest 1% of recent frames. ETW (elevated) only: WGC delivers a
    /// frame only when the window's content changed, so its timing isn't frame time.
    pub low_1pct_fps: Option<f32>,
}

// ── Temperatures ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct TempSnapshot {
    pub cpu_celsius: Option<f32>,
    pub gpu_celsius: Option<f32>,
}

// ── Rolling history ───────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct MetricHistory {
    pub data: VecDeque<f32>,
    pub max_len: usize,
}

impl MetricHistory {
    pub fn new(max_len: usize) -> Self {
        Self {
            data: VecDeque::with_capacity(max_len),
            max_len,
        }
    }

    pub fn push(&mut self, value: f32) {
        if self.data.len() >= self.max_len {
            self.data.pop_front();
        }
        self.data.push_back(value);
    }

    pub fn as_vec(&self) -> Vec<f64> {
        self.data.iter().map(|&v| v as f64).collect()
    }

}

// ── Formatting helpers ────────────────────────────────────────────────────────

pub fn fmt_bytes(bytes: u64) -> String {
    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;
    const KIB: u64 = 1024;
    if bytes >= GIB {
        format!("{:.1} GiB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.0} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.0} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} B")
    }
}

pub fn fmt_bps(bps: u64) -> String {
    const MBPS: u64 = 1_000_000;
    const KBPS: u64 = 1_000;
    if bps >= MBPS {
        format!("{:.1} MB/s", bps as f64 / MBPS as f64)
    } else if bps >= KBPS {
        format!("{:.0} KB/s", bps as f64 / KBPS as f64)
    } else {
        format!("{bps} B/s")
    }
}

/// Splits a bytes-per-second value into (numeric string, unit) for the right-panel display.
pub fn fmt_bps_parts(bps: u64) -> (String, &'static str) {
    const MBPS: u64 = 1_000_000;
    const KBPS: u64 = 1_000;
    if bps >= MBPS {
        (format!("{:.1}", bps as f64 / MBPS as f64), "MB/s")
    } else if bps >= KBPS {
        (format!("{:.0}", bps as f64 / KBPS as f64), "KB/s")
    } else {
        (format!("{bps}"), "B/s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(name: &str, key: &str, vram_gb: u64) -> GpuAdapter {
        GpuAdapter { name: name.into(), key: key.into(), dedicated_vram: vram_gb << 30 }
    }

    #[test]
    fn auto_picks_the_discrete_gpu_even_when_it_is_not_first() {
        // Optimus order: the integrated GPU drives the display, so DXGI lists it first.
        let list = [gpu("Intel UHD", "8086:a788:0", 0), gpu("RTX 4050", "10de:28a1:0", 6)];
        assert_eq!(auto_adapter(&list), 1);
        assert_eq!(resolve_adapter(&list, None, 0), 1, "a never-chosen index 0 means auto");
    }

    #[test]
    fn a_saved_key_wins_and_a_missing_one_falls_back_to_auto() {
        let list = [gpu("Intel UHD", "8086:a788:0", 0), gpu("RTX 4050", "10de:28a1:0", 6)];
        assert_eq!(resolve_adapter(&list, Some("8086:a788:0"), 0), 0);
        assert_eq!(resolve_adapter(&list, Some("gone:0000:0"), 0), 1);
        assert_eq!(resolve_adapter(&list, None, 1), 1, "legacy explicit pick is honoured");
        assert_eq!(resolve_adapter(&list, None, 7), 1, "stale legacy index falls back to auto");
        assert_eq!(resolve_adapter(&[], None, 0), 0);
    }

    #[test]
    fn the_system_drive_is_found_wherever_sysinfo_lists_it() {
        let disk = |m: &str| DiskSnapshot { mount: m.into(), ..Default::default() };
        let disks = [disk("D:\\"), disk("C:\\"), disk("E:\\")];
        assert_eq!(pick_system_disk(&disks, "C:").unwrap().mount, "C:\\");
        assert_eq!(pick_system_disk(&disks, "c:\\").unwrap().mount, "C:\\");
        assert_eq!(pick_system_disk(&disks, "Z:").unwrap().mount, "D:\\", "falls back to the first");
        assert!(pick_system_disk(&[], "C:").is_none());
    }
}
