# BS-ComputerMonitor — Agent Context

## What this repo is

egui/eframe Windows desktop system monitor. Displays CPU, GPU, memory, disk, and network stats as live cards with per-metric accent colours, a ping latency panel, an FPS overlay, and a system tray icon. Metrics from sysinfo (general stats), WMI (hardware temps), ETW (FPS counting), and WGC/DX11 (GPU capture).

> **Agent context. Do this first, whichever AI tool you are.** Before any other work, open every file
> listed under *Read at session start* with your file-read tool. They are **not** loaded automatically.
> If one cannot be read, tell the user instead of carrying on without it.
> The *Read before you…* table is read on demand: open the named note when your task matches the row,
> before you change anything in that area.

## Read at session start

- `c:\_repos\Obsidian\Notes\Claude\Reference\Core-Rules.md`
- `c:\_repos\Obsidian\Notes\Claude\Reference\Core-Rules-Rust.md`
- `c:\_repos\Obsidian\Notes\Claude\Projects\BS-ComputerMonitor Claude Context.md`

## Read before you…

| Before you… | Read (path under `c:\_repos\Obsidian\Notes\Claude\`) |
|---|---|
| create a source file or script, or set a version | `Reference/Author-Version-Standards.md` |
| change UI, layout, themes, settings persistence or app architecture | `Reference/Rust-Desktop-Standards.md` (the matching section) |
| call a Windows API, touch audio, capture or displays, or spawn a process | `Reference/Windows-Platform-Gotchas.md` (the matching section) |
| recommend an architecture, a dependency or a pattern | search `Reference/Cross-Project-Anti-Patterns.md` |

## Pinned dependency versions — do not change without a concrete reason

| Crate | Pinned version | Why |
|-------|---------------|-----|
| egui / eframe / egui_plot | `0.34` (egui_plot `0.35`, its egui-0.34 release) | On 0.34, matching BS-SysAudit-Rust and BS-Gmail; upgrade all egui-family crates together or not at all. eframe stays on **glow** (`default-features = false`): its wgpu default pulls a `windows` version that clashes inside wgpu-hal. Use the 0.34 API: `App::ui(&mut self, ui, frame)` (not `update`; `let ctx = ui.ctx().clone()`), `egui::Panel::top/bottom/left/right` and `CentralPanel` shown with `.show_inside(ui, ..)`, `exact_size`/`min_size`/`max_size`, `CornerRadius` (u8) and `.corner_radius()`, `Margin` in i8, `Frame::NONE`/`Frame::new()`, `ctx.set_global_style`/`global_style`, `ctx.content_rect()`, `rect`/`rect_stroke` with a `StrokeKind` (`Middle` here, 0.29's centred stroke), `Shape::mesh`, `ctx.fonts_mut`, `FontData` in an `Arc`, and the `egui::Popup` builder for popups |
| sysinfo | `0.39` | Moved from 0.32 (2026-12): `RefreshKind::nothing()`/`ProcessRefreshKind::nothing()` (no `new()`), `Disks`/`Networks`/`Components::refresh(remove_not_listed: bool)` with no `refresh_list` (the 30 s tick passes `true`; other ticks refresh each disk's storage only and networks with `false`), `Component::temperature()` returns `Option<f32>` |
| windows | `0.57` | Must stay aligned with `wmi = 0.13` transitive dependency |

## Key constraints

- **`unsafe` is required** — 25+ unsafe blocks for ETW, DX11, and WGC Windows API calls. Do NOT add `#![deny(unsafe_code)]`.
- **Theme:** Custom per-metric `Theme` struct with a `ThemeId` enum (8 themes: CoralStorm, Shibui, Kasane, ColdSteel, Jizo, HotSteel, Terminal, Washi — matching `Theme-Palettes-and-Templates.md` 2026-12-05b). This app maps the vault tokens onto its own fields, the same way for every theme (written at the top of the palettes in `theme.rs`): `titlebar_bg` = `slider_track`, `card_border` = `widget_border`, `hover_bg` = `selection_bg`, ok/warn/crit = success/warning/error, and `accent` = the theme's accent, used for the title, the Settings window and the hover/active glow. Jizo and Washi are **light**: `apply()` picks `Visuals::light()` from `is_light()` (background luminance), so never hard-code white or a dark-only colour outside `theme.rs`. Default is `Terminal`, Sean's recorded exception to the standard's Cold Steel (2026-12-05); `the_default_theme_is_terminal` pins it. Saved settings always carry `theme_id`, so only a first run or Reset sees the default. `theme_id` is persisted in `CardVisibility`/`config.json`. Live switching via `prev_theme_id` diff in `ui()`. The metric accents (cpu/mem/gpu/net/disk/temp) are this app's own: a shared neon set on the dark themes, with a few reds lifted per theme where a surface is too light (Coral Storm, Shibui, Kasane), and one darker set of the same hues shared by Jizo and Washi. `every_theme_meets_contrast_minimums` in `theme.rs` gates all of it: the vault minimums on all three surfaces, and 4.5:1 for metric accents on `bg` and `card_bg`, where they are drawn.
- **Console in debug:** `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` — the terminal is visible in debug for `env_logger`. Intentional; do not change.
- **Elevation:** release builds embed a `requireAdministrator` manifest from `build.rs`, gated on `PROFILE == "release"`. Debug and `cargo test` builds run unelevated on purpose: the test harness would otherwise fail with os error 740, and debug keeps the About screen's "not elevated" state in use. Do not make the manifest unconditional. Auto-start at login would need a Task Scheduler task with highest privileges, because Windows skips elevated exes in the Run key and the Startup folder.
- **Settings/Help/About window (`src/ui/about.rs`):** three tabs of collapsible sections, with Reset/Close pinned outside the scroll area. Its colours come only from the active `Theme`, and its secondary text is blended from `text_primary`, not `text_subtle`. `secondary_text_stays_readable_on_every_theme` holds that text to 4.5:1, so a new theme must pass it. Reset asks for confirmation first. The ABOUT tab's CONTACT row links to this repo's GitHub Issues; the app shows no personal email (vault `About-Screen-Standards.md`, 2026-12-05).
- **rustfmt is not repo-wide:** `cargo fmt --check` fails on code that has never been formatted, and CI does not run it. Format only files you add or rewrite (`rustfmt --edition 2021 <file>`) and never reformat the rest as a side effect.
- **Optional cards:** `CardVisibility::shown()` is the one list of the 8 optional cards and fixes their animation slots (`N_OPTIONAL`; TOP CPU = 6, TOP MEM = 7). A new card adds a field there and a slot, never another hand-written bool array. A new card's serde default is `false`, so upgrading doesn't grow the window.
- **Settings load:** `CardVisibility` has a struct-level `#[serde(default)]` reading the hand-written `Default`. The TOP flags' field-level `#[serde(default)]` (ON for a first run and Reset, OFF on upgrade) is a recorded outlier. Load once, in `MonitorApp::new`. An unreadable `config.json` sets `read_only`, and nothing saves over it that session, Reset included. A file that fails to parse is renamed `config.json.corrupt-<stamp>` before defaults apply. The `app::tests` load tests pin all of this.
- **GPU adapter:** `gpu_adapter` stores a DXGI `vendor:device:subsys` key; `None` means auto, the adapter with the most dedicated VRAM. Never key it on the DXGI index, the friendly name or the LUID. A non-zero legacy `selected_gpu_index` is still honoured. `models::resolve_adapter` holds the rule, and its tests pin it.
- **HUD modes:** `HudMode::row_height` is the one formula both `compact_row` and `compact_window_height` use, and `the_window_fits_every_mode_and_full_is_unchanged` pins Full to the pre-mode height. `hud_mode` is read through `lenient`, so an unknown value becomes `Full` instead of failing the file. A new enum on disk does the same.
- **FPS 1% low:** ETW only. Frame intervals come from `EventHeader.TimeStamp` (100 ns units), never `Instant::now()` in the callback, because real-time ETW delivers events in batches. The per-process ring is allocated once at insert and never grows in the callback.
- **Screen readers:** cards and title-bar icons are painted, so each card's `compact_row` sets a `widget_info` label (`spoken_label`) and each icon button goes through `named()`. A new card or button needs the same. To check, read the tree with UI Automation (`AutomationElement.FromHandle`), which doesn't touch the mouse or focus.
- **Logging:** default filter `warn,bc_computer_monitor=info`. Log lifecycle and saved-state changes at `info` and anything per sample at `debug`. `the_info_filter_names_this_crate` pins the crate name. Settings go through `write_atomic` and log what changed. Lines are stamped `[HH:MM:SS.mmm +mmm:ss.mmm LEVEL]`, with a `date is now` line after midnight. The banner carries the version, pid and exe path. The `session.running` marker is written after the single-instance check, re-stamped every minute by the collector, and cleared in `on_exit`. A marker left behind is classified from the System event log: 1074/6006 near the last stamp means a shutdown (logged at `info`), 41/6008 means a power loss, and anything else is a crash or a kill (`warn`). `the_system_log_accepts_the_queries` runs the XPath against the real log.
- **Folders:** settings in `%APPDATA%\BSComputerMonitor\config.json` and logs in `%LOCALAPPDATA%\BSComputerMonitor\logs`, both named by `logging::APP_DIR`. Until 2026-10-28 settings were in `BCComputerMonitor`: `migrate_config` copies that file over and renames it `config.json.migrated`. The single-instance mutex keeps its `BC` name.
- **Repaint budget:** idle is 500 ms, and ambient effects (the warn/crit pulse, armed passthrough) use `AMBIENT_REPAINT` (100 ms). Only card animations get an immediate `request_repaint()`. egui subtracts a predicted frame time from `request_repaint_after`, so a 33 ms pulse redrew at vsync (~58 fps, about 8% CPU, fixed 2026-10-24). `ambient_repaint_stays_well_above_a_frame` gates it. **Input redraws are not vsync-capped here**: hovering drew 191–297 frames/s, so `pace_frame` caps the **root** viewport at 60 fps (`MIN_FRAME`). Never pace the Settings viewport: that starved the root's repaint and froze the cards. To measure, run with `RUST_LOG=warn,bc_computer_monitor=debug`: the log then shows UI frames/s (with counts of animating and input frames, and whether Settings is open), collector tick timings and ETW events/s. The release exe runs unelevated for scripted tests with `__COMPAT_LAYER=RunAsInvoker`.
- **Releases:** follow `Reference/Release-and-Distribution-Standards.md`, and build the release exe with `scripts/build-release.ps1`, never a bare `cargo build --release`: it remaps the profile and repo paths (read from the environment) out of the exe and fails if any remain. The `.pdb` still holds the linker's own paths under the profile. The asset must stay named `bc-computer-monitor.exe`, because the README and the BagPipes site use the `releases/latest/download` link. Before the release commit, run `cargo about generate about.hbs -o THIRD-PARTY-NOTICES.html` so the notices match `Cargo.lock`, and attach that file to the release. Its `LicenseRef-UFL-1.0` warning is expected: the font licences are written into `about.hbs`. A new embedded font adds its licence there and in `assets/`. A change to what the app accesses updates the README's "What it accesses" section.
- **File headers:** every `.rs` file (and `build.rs`) starts with `// Author  : Sean Ryan` and `// Company : BagPipes`, with no address and no `Version :` line; `tests/source_headers.rs` walks the tree and still accepts the old form with the address, per the standard.
- **`windows` + `wmi` must be updated together** — transitive version coupling.
- **Minimal edits** — prefer targeted changes; do not refactor surrounding code unless the task requires it.

## After this session

Run **`/wrapup`** (`c:\_repos\Obsidian\Notes\Claude\Skills\wrapup\SKILL.md`). It is the procedure; this section only adds to it. This repo's project note: `Projects/BS-ComputerMonitor Claude Context.md`.
