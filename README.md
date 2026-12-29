# BS Computer Monitor
![CI](https://github.com/seanmryan73/BS-ComputerMonitor/actions/workflows/ci.yml/badge.svg)

A blazing-fast Windows system monitor built in Rust with an egui GPU-accelerated UI.

## Download

**[Download the latest bc-computer-monitor.exe](https://github.com/seanmryan73/BS-ComputerMonitor/releases/latest/download/bc-computer-monitor.exe)**. It is a single portable file with no installer. Version notes and checksums are on the [releases page](https://github.com/seanmryan73/BS-ComputerMonitor/releases).

The exe is not code-signed, so Windows shows two prompts:

- **SmartScreen** may say "Windows protected your PC". Choose **More info**, then **Run anyway**.
- **User Account Control** asks for administrator rights and shows "Unknown publisher" on every launch.

Only run it if you trust this source. You can also read the code and build it yourself (see [Build & Run](#build--run)).

## What it accesses

- **Administrator rights:** GPU utilization, temperatures and FPS counting need elevated access.
- **Network:** it sends an ICMP ping to the configured target every 5 seconds while it runs, even if the PING card is hidden. The default target is `1.1.1.1` (Cloudflare), and you can change it in Settings.
- **Foreground window:** FPS counting uses Windows event tracing and Windows Graphics Capture. Captured frames are counted and discarded, not saved. The window title is read so the FPS card can show it.
- **Other programs:** the TOP CPU / TOP MEM cards and the FPS card's program name come from the process list Windows keeps (names, CPU time, memory). The app never opens another program or reads its memory, so it doesn't touch a game or its anti-cheat.
- **Local files:** settings are in `%APPDATA%\BSComputerMonitor`, logs are in `%LOCALAPPDATA%\BSComputerMonitor\logs`.

## Features

| Card | Metrics |
|------|---------|
| CPU | Usage %, live clock speed (GHz, as Task Manager shows it), core count, sparkline, session peak |
| Memory | Usage %, used / total, sparkline, session peak |
| FPS | Foreground game/app frame rate, frame time (ms), 1% low (when run as Administrator), window title on hover (toggleable) |
| GPU | Utilization % (the busiest engine, as Task Manager shows it), VRAM used / total, sparkline, session peak (toggleable) |
| Network | RX / TX speeds, bandwidth fill bar vs configurable cap, sparkline (toggleable) |
| Disk | Windows drive (C:) usage %, free space, every drive on hover, sparkline, session peak (toggleable) |
| Temp | CPU & GPU °C, sparkline, session peak (toggleable) |
| Ping | Latency to a configurable target (toggleable) |
| Top CPU / Top Mem | Heaviest processes by CPU and memory (toggleable; on for a new install, off after an upgrade) |

Each card shows a gradient fill bar, a ghost sparkline trend, and a white session-peak tick.  
Warn/crit thresholds trigger animated pulsing glow rings.

### Window & UI

- Frameless custom-chrome window — drag, minimise, resize handles, close
- Screen readers: Narrator reads each card as text ("CPU 17.8 percent, 2.1 GHz, 16c") and names every title-bar button.
- HUD modes (the bars button in the title bar, or Settings › APPEARANCE): **Full** shows everything, **Compact** keeps values and bars, **Minimal** shows values only in short rows. The window resizes to fit.
- Ten themes, switchable live: Coral Storm, Shibui, DarkRoom (default), Cold Steel, Jizo, Hot Steel, Terminal, Washi, Verdigris Steel and Copper Steel, each with its own card colours. Jizo is light.
- Colour-coded health indicators: emerald → amber gold → ruby
- CRT scanline overlay
- Hover highlight on every card
- Per-card height-collapse animation when cards are toggled on/off

### Display

Compact mode — value + sub-label + fill bar + sparkline per row.  
Font size is freely adjustable (11 – 60 pt) via the settings panel; the window height auto-snaps to fit.

### Configuration (persisted to `%APPDATA%\BSComputerMonitor\config.json`)

- Toggle individual cards on/off — FPS, GPU, NET, DISK, TEMP
- Value font size slider
- Window opacity — 15 % to 100 % via Win32 `SetLayeredWindowAttributes`
- Network bandwidth cap (10 Mbps → 10 Gbps) — sets 100 % on the NET fill bar
- GPU adapter selector (multi-GPU systems)
- Reset to defaults

### Game overlay / passthrough

- Click-through passthrough mode — the monitor floats over your game, all clicks pass through
- Toggled via the **crosshair button** in the top-left of the title bar
- Passthrough auto-enables pin-on-top
- Hold **Ctrl** while passthrough is active to temporarily capture input (drag, resize, toggle off)
- Both passthrough and pin-on-top always reset to OFF on restart

### Help / Settings

- Click **?** in the title bar to open the settings panel as a separate opaque OS window
- Positions to the left of the main window so changes are visible live

### System tray

- Minimise-to-tray support with live CPU / GPU tooltip
- Right-click menu: **Show** / **Exit**

## Requirements

- 64-bit Windows. Developed and tested on Windows 11. GPU utilization needs WDDM 2.7+ (Windows 10 2004 or later).
- To build from source: the Rust toolchain pinned in `rust-toolchain.toml`, MSVC target (`x86_64-pc-windows-msvc`)
- Admin rights: the release exe asks for UAC elevation on launch, because GPU utilization %, CPU/GPU temps and FPS counting need elevated access. Debug builds run unelevated.

## Build & Run

```powershell
cargo run                   # debug
cargo run --release         # optimised (~5 MB binary)
```

## Architecture

```
collector thread (2 s interval)
  sysinfo  ──► CPU, memory, disks, network, component temps
  WMI      ──► GPU name, VRAM total (Win32_VideoController)
  PDH      ──► GPU utilization % (GPU Engine \ Utilization Percentage, "3d" filter)
  DXGI     ──► VRAM used (IDXGIAdapter3::QueryVideoMemoryInfo)
      │
      ▼
Arc<RwLock<SystemSnapshot>>        Arc<RwLock<FpsSnapshot>>  ◄── fps_collector thread
      │                                        │                    (WGC / ETW)
      └─────────────────┬─────────────────────┘
                        ▼
UI thread (egui, 60 fps)
  MonitorApp::ui()
    ├─ Win32 opacity   (SetLayeredWindowAttributes)
    ├─ passthrough     (GetAsyncKeyState + ViewportCommand::MousePassthrough)
    ├─ pin-on-top      (ViewportCommand::WindowLevel, auto-coupled to passthrough)
    ├─ card animations (height-collapse squish per optional card)
    ├─ system tray     (tooltip update + Show/Exit commands)
    └─ draw: titlebar · compact cards · settings viewport · scanlines

Config
  Arc<Mutex<CardVisibility>>  ── shared between main viewport and settings viewport
  serde_json ──► %APPDATA%\BSComputerMonitor\config.json
  passthrough + pin-on-top are session-only (#[serde(skip)], always OFF on launch)
```

## Known limitations

| Issue | Root cause | Fix path |
|-------|-----------|----------|
| No disk I/O speeds | Not collected (sysinfo 0.32 had no per-disk I/O) | sysinfo 0.39's `Disk::usage()` with `DiskRefreshKind::with_io_usage`, or `pdh` |
| GPU util may show N/A | Needs WDDM 2.7+ and admin | DXGI / nvml-wrapper fallback |
| Temps may be empty | Needs admin or compatible sensors | LHM/OHM WMI provider fallback |
| RTX 50-series (Blackwell) GPU util | PDH engine name may differ from `"3d"` | Diagnostic needed |

## Roadmap

Bugs and requests go in [Issues](https://github.com/seanmryan73/BS-ComputerMonitor/issues).

## License

MIT, see [LICENSE](LICENSE). Bundled third-party software and fonts are listed in [THIRD-PARTY-NOTICES.html](THIRD-PARTY-NOTICES.html), with the font licences in [assets](assets).
