// Author  : Sean Ryan
// Company : BagPipes

//! Background data-collection thread.
//!
//! Spawns a single OS thread that refreshes sysinfo every 2 seconds and writes
//! a new [`SystemSnapshot`] into the shared `Arc<RwLock<_>>`.  The UI thread
//! reads from that lock without blocking the collector.

use std::{
    sync::{Arc, RwLock},
    thread,
    time::{Duration, Instant},
};

use sysinfo::{
    Components, CpuRefreshKind, DiskRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System,
};

use crate::{app::CardVisibility, models::*, procinfo};
use std::sync::Mutex;

pub const INTERVAL: Duration = Duration::from_secs(2);

/// Ticks between full re-enumerations of drives and network adapters (15 × 2 s = 30 s).
const LIST_REFRESH_TICKS: u64 = 15;

/// Current clock from the base clock and `% Processor Performance` (100 = base).
fn live_mhz(base_mhz: u64, perf_pct: f32) -> u64 {
    (base_mhz as f64 * f64::from(perf_pct) / 100.0).round() as u64
}

pub fn start(snapshot: Arc<RwLock<SystemSnapshot>>, card_vis: Arc<Mutex<CardVisibility>>) {
    thread::Builder::new()
        .name("collector".into())
        .spawn(move || run(snapshot, card_vis))
        .expect("failed to spawn collector thread");
}

fn run(snapshot: Arc<RwLock<SystemSnapshot>>, card_vis: Arc<Mutex<CardVisibility>>) {
    let refresh = RefreshKind::nothing()
        .with_cpu(CpuRefreshKind::everything())
        .with_memory(MemoryRefreshKind::everything());

    let mut sys = System::new_with_specifics(refresh);
    let mut disks = Disks::new_with_refreshed_list();
    let mut networks = Networks::new_with_refreshed_list();
    let mut components = Components::new_with_refreshed_list();

    #[cfg(windows)]
    let mut gpu_col = gpu_win::GpuCollector::new();

    // Processes come from procinfo, which opens none of them. Never sysinfo's process refresh
    // (`refresh_all` included): it opens every process, games too, with PROCESS_VM_READ.
    let mut procs = procinfo::CpuSampler::default();
    let wants_procs = |v: &Mutex<CardVisibility>| v.lock().map(|g| g.show_top_cpu || g.show_top_mem).unwrap_or(false);

    // Let sysinfo warm up before computing first CPU delta; the process list too, when it's shown.
    sys.refresh_cpu_all();
    sys.refresh_memory();
    if wants_procs(&card_vis) {
        if let Some(rows) = procinfo::list() {
            procs.sample(rows, Instant::now());
        }
    }
    thread::sleep(Duration::from_millis(700));

    let mut prev_tick = Instant::now();
    let mut last_heartbeat = Instant::now();
    let mut ticks: u64 = 0;

    loop {
        ticks += 1;
        if last_heartbeat.elapsed() >= crate::logging::HEARTBEAT {
            crate::logging::touch_session_marker();
            last_heartbeat = Instant::now();
        }
        let tick = Instant::now();
        // Actual time since last refresh — used for accurate bytes/sec. A gap far
        // beyond the interval means the machine slept: sysinfo's byte deltas then
        // cover the whole gap, so the rates from this tick are discarded instead
        // of spiking the history and session peak.
        let raw_secs = tick.duration_since(prev_tick).as_secs_f64();
        // The first tick's byte counts also cover the warm-up, which the clamped time below doesn't,
        // so its rates read high and set the NET card's session peak: discard them too.
        let discard_rates = ticks == 1 || raw_secs > INTERVAL.as_secs_f64() * 2.0;
        let actual_secs = raw_secs.clamp(0.5, 10.0);
        prev_tick = tick;

        sys.refresh_cpu_all();
        sys.refresh_memory();
        // Per tick, only the free space of drives already known is refreshed; a USB drive added
        // later needs the list re-enumerated (a few ms, so every 30 s), which also drops gone
        // drives and adapters. sysinfo's network refresh picks up a new adapter on any tick.
        if ticks.is_multiple_of(LIST_REFRESH_TICKS) {
            disks.refresh(true);
            networks.refresh(true);
        } else {
            for disk in disks.list_mut() {
                disk.refresh_specifics(DiskRefreshKind::nothing().with_storage());
            }
            networks.refresh(false);
        }
        components.refresh(false);
        let t_sys = tick.elapsed();

        #[cfg(windows)]
        let (gpu_key, gpu_index) = card_vis
            .lock()
            .map(|g| (g.gpu_adapter.clone(), g.selected_gpu_index))
            .unwrap_or((None, 0));
        #[cfg(windows)]
        let (gpu, acpi_cpu_temp, cpu_perf) = gpu_win::collect(&mut gpu_col, gpu_key.as_deref(), gpu_index);
        #[cfg(not(windows))]
        let (gpu, acpi_cpu_temp, cpu_perf) = (GpuSnapshot::default(), None::<f32>, None::<f32>);
        let t_gpu = tick.elapsed();

        let mut new_snap = build(&sys, &disks, &networks, &components, gpu, acpi_cpu_temp, actual_secs, discard_rates);
        new_snap.cpu.live_mhz = cpu_perf.map(|p| live_mhz(new_snap.cpu.frequency_mhz, p));

        // Listing every process costs a few ms, so only do it while a TOP card is on.
        if wants_procs(&card_vis) {
            if let Some(rows) = procinfo::list() {
                let (rows, cpu_valid) = procs.sample(rows, Instant::now());
                let (top_cpu, top_mem) = top_processes(rows, new_snap.cpu.logical_cores, TOP_N);
                // Just switched on, the CPU figures have nothing to compare with, so TOP CPU stays
                // empty ("waiting…") for this one tick. Memory is current.
                if cpu_valid {
                    new_snap.top_cpu = top_cpu;
                }
                new_snap.top_mem = top_mem;
            }
        } else {
            procs.reset();
        }

        if let Ok(mut guard) = snapshot.write() {
            *guard = new_snap;
        }

        let elapsed = tick.elapsed();
        log::debug!(
            "collector tick: sysinfo {:?}, gpu+temps {:?}, processes {:?}, total {:?}",
            t_sys,
            t_gpu - t_sys,
            elapsed - t_gpu,
            elapsed
        );
        if elapsed < INTERVAL {
            thread::sleep(INTERVAL - elapsed);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build(
    sys: &System,
    disks: &Disks,
    networks: &Networks,
    components: &Components,
    gpu: GpuSnapshot,
    acpi_cpu_temp: Option<f32>,
    actual_secs: f64,
    discard_rates: bool,
) -> SystemSnapshot {
    // ── CPU ──────────────────────────────────────────────────────────────────
    let cpus = sys.cpus();
    let cpu = CpuSnapshot {
        total_usage: sys.global_cpu_usage(),
        per_core: cpus.iter().map(|c| c.cpu_usage()).collect(),
        frequency_mhz: cpus.first().map(|c| c.frequency()).unwrap_or(0),
        live_mhz: None, // filled from PDH by the caller
        logical_cores: cpus.len(),
        brand: cpus
            .first()
            .map(|c| c.brand().trim().to_owned())
            .unwrap_or_default(),
    };

    // ── Memory ────────────────────────────────────────────────────────────────
    let memory = MemorySnapshot {
        used_bytes: sys.used_memory(),
        total_bytes: sys.total_memory(),
        available_bytes: sys.available_memory(),
        swap_used_bytes: sys.used_swap(),
        swap_total_bytes: sys.total_swap(),
    };

    // ── Disks ─────────────────────────────────────────────────────────────────
    let disk_list = disks
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|d| DiskSnapshot {
            name: d.name().to_string_lossy().into_owned(),
            mount: d.mount_point().to_string_lossy().into_owned(),
            used_bytes: d.total_space().saturating_sub(d.available_space()),
            total_bytes: d.total_space(),
            read_bps: 0,  // not collected yet; sysinfo's Disk::usage() could supply it
            write_bps: 0,
        })
        .collect();

    // ── Network ───────────────────────────────────────────────────────────────
    let mut total_rx = 0u64;
    let mut total_tx = 0u64;
    let interfaces = networks
        .iter()
        .map(|(name, data)| {
            // sysinfo gives delta bytes since last refresh; convert to bytes/sec.
            let secs = actual_secs.max(0.001);
            let (rx, tx) = if discard_rates {
                (0, 0)
            } else {
                (
                    (data.received() as f64 / secs) as u64,
                    (data.transmitted() as f64 / secs) as u64,
                )
            };
            total_rx += rx;
            total_tx += tx;
            NetInterface {
                name: name.clone(),
                rx_bps: rx,
                tx_bps: tx,
            }
        })
        .collect();

    let network = NetworkSnapshot {
        interfaces,
        total_rx_bps: total_rx,
        total_tx_bps: total_tx,
    };

    // ── Temperatures ──────────────────────────────────────────────────────────
    // Prefer ACPI thermal zones (no-admin) → fall back to sysinfo components (admin).
    let cpu_temp = acpi_cpu_temp.or_else(|| {
        components
            .iter()
            .find(|c| {
                let lbl = c.label().to_lowercase();
                lbl.contains("package") || lbl.contains("cpu") || lbl.contains("core 0")
            })
            .and_then(|c| c.temperature())
    });

    let gpu_temp = gpu.temperature_celsius.or_else(|| {
        components
            .iter()
            .find(|c| c.label().to_lowercase().contains("gpu"))
            .and_then(|c| c.temperature())
    });

    let temps = TempSnapshot {
        cpu_celsius: cpu_temp,
        gpu_celsius: gpu_temp,
    };

    SystemSnapshot {
        cpu,
        memory,
        gpu,
        disks: disk_list,
        network,
        temps,
        top_cpu: Vec::new(),
        top_mem: Vec::new(),
    }
}

// ── Top processes ─────────────────────────────────────────────────────────────

/// Rows kept in each TOP list (the tooltip shows all of them).
const TOP_N: usize = 5;

/// Heaviest processes by CPU and by memory, grouped by executable name, from
/// `(pid, name, percent of one core, working set)` rows.
fn top_processes(rows: Vec<(u32, String, f32, u64)>, logical_cores: usize, n: usize) -> (Vec<ProcEntry>, Vec<ProcEntry>) {
    let mut groups = group_processes(rows.into_iter(), logical_cores);

    groups.sort_by_key(|e| std::cmp::Reverse(e.mem_bytes));
    let top_mem = groups.iter().take(n).cloned().collect();
    groups.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
    groups.truncate(n);
    (groups, top_mem)
}

/// Sums `(pid, name, cpu_per_core_pct, mem_bytes)` rows per name, dropping a
/// trailing `.exe` and the idle process (pid 0). CPU arrives per core,
/// so a busy process can read 800 % on 8 cores; dividing by the core count gives
/// Task Manager's share of the whole machine.
fn group_processes(
    rows: impl Iterator<Item = (u32, String, f32, u64)>,
    logical_cores: usize,
) -> Vec<ProcEntry> {
    let cores = logical_cores.max(1) as f32;
    let mut by_name: std::collections::HashMap<String, ProcEntry> = std::collections::HashMap::new();
    for (pid, name, cpu, mem) in rows {
        if pid == 0 {
            continue;
        }
        let name = procinfo::strip_exe(name);
        let e = by_name.entry(name.clone()).or_insert_with(|| ProcEntry { name, ..Default::default() });
        e.count += 1;
        e.cpu_pct += cpu / cores;
        e.mem_bytes += mem;
    }
    by_name.into_values().collect()
}

/// GPU utilisation as Task Manager shows it: each engine's load summed over the processes using
/// it, then the busiest engine. PDH lists one `GPU Engine` instance per process and engine, named
/// `pid_…_luid_0x…_0x…_phys_0_eng_0_engtype_3D`. Until 2026-12-07 this added up every 3D
/// instance and never matched NVIDIA's `Compute_0`, so it could disagree with Task Manager.
///
/// `luid` limits it to the chosen adapter when any instance carries that LUID; when none does
/// (GPU Engine names may carry the display adapter's LUID instead of DXGI's), every adapter counts
/// rather than reading 0%.
#[cfg_attr(not(windows), allow(dead_code))]
fn busiest_engine(values: &[(String, f64)], luid: Option<&str>) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    let lower: Vec<(String, f64)> = values.iter().map(|(n, v)| (n.to_ascii_lowercase(), *v)).collect();
    let luid = luid.filter(|l| lower.iter().any(|(n, _)| n.contains(l)));
    let mut engines: std::collections::HashMap<&str, f64> = std::collections::HashMap::new();
    for (name, val) in &lower {
        if luid.is_some_and(|l| !name.contains(l)) {
            continue;
        }
        // The engine is everything from `luid_` to `_engtype_`; the pid prefix is dropped.
        let from = name.find("luid_").unwrap_or(0);
        let to = name.find("_engtype_").unwrap_or(name.len()).max(from);
        *engines.entry(&name[from..to]).or_default() += val.max(0.0);
    }
    let busiest = engines.into_values().fold(0.0_f64, f64::max);
    Some(busiest.min(100.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pid: u32, name: &str, cpu: f32, mem: u64) -> (u32, String, f32, u64) {
        (pid, name.to_owned(), cpu, mem)
    }

    #[test]
    fn processes_group_by_name_and_scale_cpu_to_the_machine() {
        let rows = vec![
            row(0, "System Idle Process", 700.0, 0),
            row(10, "chrome.exe", 40.0, 300),
            row(11, "chrome.exe", 40.0, 200),
            row(12, "Code.EXE", 8.0, 900),
        ];
        let mut g = group_processes(rows.into_iter(), 8);
        g.sort_by(|a, b| a.name.cmp(&b.name));

        assert_eq!(g.len(), 2, "idle process dropped, chrome merged");
        assert_eq!(g[0], ProcEntry { name: "Code".into(), count: 1, cpu_pct: 1.0, mem_bytes: 900 });
        assert_eq!(g[1], ProcEntry { name: "chrome".into(), count: 2, cpu_pct: 10.0, mem_bytes: 500 });
    }

    #[test]
    fn live_clock_scales_the_base_clock_by_processor_performance() {
        assert_eq!(live_mhz(2500, 100.0), 2500);
        assert_eq!(live_mhz(2500, 184.0), 4600, "boost");
        assert_eq!(live_mhz(2500, 40.0), 1000, "power saving");
    }

    #[test]
    fn gpu_load_is_the_busiest_engine_summed_over_processes() {
        let v = |n: &str, x: f64| (n.to_owned(), x);
        let a = "luid_0x00000000_0x0000d1b5";
        let rows = [
            v(&format!("pid_100_{a}_phys_0_eng_0_engtype_3D"), 30.0),
            v(&format!("pid_200_{a}_phys_0_eng_0_engtype_3D"), 25.0),
            v(&format!("pid_100_{a}_phys_0_eng_5_engtype_Compute_0"), 40.0),
            v(&format!("pid_300_{a}_phys_0_eng_3_engtype_VideoDecode"), 10.0),
            v("pid_100_luid_0x00000000_0x0000aaaa_phys_0_eng_0_engtype_3D", 90.0),
        ];
        assert_eq!(busiest_engine(&rows, Some(a)), Some(55.0), "3D 30+25 beats Compute 40; other adapter ignored");
        assert_eq!(busiest_engine(&rows, Some("luid_0xffffffff_0x0")), Some(90.0), "unknown LUID: all adapters");
        assert_eq!(busiest_engine(&rows, None), Some(90.0));
        assert_eq!(busiest_engine(&[], None), None);
        let pegged = [v(&format!("pid_1_{a}_phys_0_eng_0_engtype_3D"), 80.0), v(&format!("pid_2_{a}_phys_0_eng_0_engtype_3D"), 70.0)];
        assert_eq!(busiest_engine(&pegged, None), Some(100.0));
    }

    #[test]
    fn zero_cores_does_not_divide_by_zero() {
        let g = group_processes(vec![row(5, "a", 50.0, 1)].into_iter(), 0);
        assert_eq!(g[0].cpu_pct, 50.0);
    }
}

// ── Windows GPU (PDH + WMI + DXGI) ──────────────────────────────────────────
//
// Utilization and VRAM used come from PDH (Performance Data Helper) because
// WMI perf-formatted classes reset the delta counter on every ExecQuery call,
// always returning 0%.  PDH holds state across calls — matching what Task
// Manager and the C# reference app do.

#[cfg(windows)]
mod gpu_win {
    use std::collections::HashMap;
    use wmi::{Variant, WMIConnection};
    use windows::Win32::System::Performance::{
        PdhAddCounterW, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
        PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    };
    use windows::core::PCWSTR;

    use crate::models::{resolve_adapter, GpuAdapter, GpuSnapshot};

    // PDH handles are plain isize in windows-rs 0.57.
    // GpuCollector lives entirely on the collector thread so Send is safe.
    struct PdhGpuState {
        query:        isize,
        util_counter: isize,
        vram_counter: isize,
        temp_counter: isize,  // \Thermal Zone Information(*)\Temperature; 0 = unavailable
        /// \Processor Information(_Total)\% Processor Performance (100 = base clock, above = boost);
        /// 0 = unavailable. Added by its English name so it works on any display language.
        cpu_perf_counter: isize,
    }
    unsafe impl Send for PdhGpuState {}

    impl Drop for PdhGpuState {
        fn drop(&mut self) {
            unsafe { PdhCloseQuery(self.query); }
        }
    }

    /// Joins this (collector) thread to the multithreaded apartment and sets the
    /// default COM security, as wmi 0.13's `COMLibrary::new()` did (wmi 0.18
    /// dropped it). COM stays initialized for the thread's life.
    fn com_init() -> windows::core::Result<()> {
        use windows::Win32::Foundation::RPC_E_TOO_LATE;
        use windows::Win32::System::Com::{
            CoInitializeEx, CoInitializeSecurity, COINIT_MULTITHREADED, EOAC_NONE,
            RPC_C_AUTHN_LEVEL_DEFAULT, RPC_C_IMP_LEVEL_IMPERSONATE,
        };
        // SAFETY: plain COM set-up calls with no pointers kept.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            match CoInitializeSecurity(
                None,
                -1, // let COM choose.
                None,
                None,
                RPC_C_AUTHN_LEVEL_DEFAULT,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
                None,
            ) {
                // Security was already set for the process: fine.
                Err(e) if e.code() != RPC_E_TOO_LATE => Err(e),
                _ => Ok(()),
            }
        }
    }

    pub struct GpuCollector {
        conn:          Option<WMIConnection>,
        thermal_conn:  Option<WMIConnection>,
        lhm_conn:      Option<WMIConnection>,  // LibreHardwareMonitor WMI bridge (optional)
        cached_name:   String,
        pdh:           Option<PdhGpuState>,
        /// Hardware GPU adapters enumerated at startup, each with its `pdh_luid_key`:
        /// the lowercase "luid_0x…_0x…" fragment that PDH GPU counter instance names
        /// embed for this adapter.
        adapter_descs: Vec<(GpuAdapter, String)>,
        /// The adapter index last logged, so the choice is logged once rather than per tick.
        logged_adapter: Option<usize>,
    }

    impl GpuCollector {
        pub fn new() -> Self {
            let mut col = Self {
                conn: None, thermal_conn: None, lhm_conn: None,
                cached_name: String::new(), pdh: None, logged_adapter: None,
                adapter_descs: enumerate_dxgi_adapters(),
            };
            if com_init().is_ok() {
                if let Ok(conn) = WMIConnection::new() {
                    col.conn = Some(conn);
                    col.refresh_gpu_name();
                }
                if let Ok(tc) = WMIConnection::with_namespace_path("ROOT\\WMI") {
                    col.thermal_conn = Some(tc);
                }
                if let Ok(lhm) = WMIConnection::with_namespace_path("ROOT\\LibreHardwareMonitor") {
                    col.lhm_conn = Some(lhm);
                }
            }
            col.pdh = init_pdh();
            col
        }

        fn refresh_gpu_name(&mut self) {
            let Some(conn) = &self.conn else { return };
            let Ok(rows): Result<Vec<HashMap<String, Variant>>, _> = conn.raw_query(
                "SELECT Name, AdapterRAM FROM Win32_VideoController WHERE AdapterRAM > 0",
            ) else { return };

            // Prefer the adapter with the most VRAM (= discrete GPU).
            let best = rows.iter().max_by_key(|r| match r.get("AdapterRAM") {
                Some(Variant::UI4(v)) => *v as u64,
                Some(Variant::UI8(v)) => *v,
                _ => 0,
            });
            if let Some(row) = best {
                if let Some(Variant::String(name)) = row.get("Name") {
                    self.cached_name = name.clone();
                }
            }
        }
    }

    /// Initialise PDH query with counters for GPU engine utilisation and
    /// dedicated VRAM usage.  Performs a seed collect so the first real collect
    /// produces a valid rate.
    ///
    /// Counter name detection mirrors the C# reference app: try the WDDM 2.7+
    /// name "Utilization Percentage" first; fall back to the older "% GPU Time".
    fn init_pdh() -> Option<PdhGpuState> {
        use windows::Win32::System::Performance::PdhOpenQueryW;
        unsafe {
            let mut query: isize = 0;
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }

            // Try both known counter names; the C# reference app does the same.
            let util_candidates = [
                "\\GPU Engine(*)\\Utilization Percentage\0",
                "\\GPU Engine(*)\\% GPU Time\0",
            ];
            let mut util_counter: isize = 0;
            let mut util_ok = false;
            for name in &util_candidates {
                let path: Vec<u16> = name.encode_utf16().collect();
                if PdhAddCounterW(query, PCWSTR(path.as_ptr()), 0, &mut util_counter) == 0 {
                    util_ok = true;
                    break;
                }
                util_counter = 0;
            }

            let vram_path: Vec<u16> =
                "\\GPU Adapter Memory(*)\\Dedicated Usage\0".encode_utf16().collect();
            let mut vram_counter: isize = 0;
            let vram_ok = PdhAddCounterW(
                query, PCWSTR(vram_path.as_ptr()), 0, &mut vram_counter,
            ) == 0;

            // Thermal zone temperatures — no admin required, snapshot (not rate) counter.
            let temp_path: Vec<u16> =
                "\\Thermal Zone Information(*)\\Temperature\0".encode_utf16().collect();
            let mut temp_counter: isize = 0;
            PdhAddCounterW(query, PCWSTR(temp_path.as_ptr()), 0, &mut temp_counter);

            let perf_path: Vec<u16> =
                "\\Processor Information(_Total)\\% Processor Performance\0".encode_utf16().collect();
            let mut cpu_perf_counter: isize = 0;
            if PdhAddEnglishCounterW(query, PCWSTR(perf_path.as_ptr()), 0, &mut cpu_perf_counter) != 0 {
                cpu_perf_counter = 0;
            }

            if !util_ok && !vram_ok && temp_counter == 0 && cpu_perf_counter == 0 {
                PdhCloseQuery(query);
                return None;
            }

            // Seed sample — rate counters return 0 until they have two samples.
            PdhCollectQueryData(query);

            Some(PdhGpuState { query, util_counter, vram_counter, temp_counter, cpu_perf_counter })
        }
    }

    /// Returns the GPU snapshot, the CPU temperature and the CPU's `% Processor Performance`.
    pub fn collect(
        col: &mut GpuCollector,
        adapter_key: Option<&str>,
        legacy_index: usize,
    ) -> (GpuSnapshot, Option<f32>, Option<f32>) {
        // Advance PDH — computes delta from the previous seed/collect call.
        if let Some(pdh) = &col.pdh {
            unsafe { PdhCollectQueryData(pdh.query); }
        }

        let adapters: Vec<GpuAdapter> = col.adapter_descs.iter().map(|(a, _)| a.clone()).collect();
        let chosen = resolve_adapter(&adapters, adapter_key, legacy_index);
        let (name, vram_total, luid) = col.adapter_descs.get(chosen)
            .map(|(a, l)| (a.name.clone(), a.dedicated_vram, Some(l.as_str())))
            .unwrap_or((col.cached_name.clone(), 0, None));

        // Filter utilization/VRAM to the selected adapter so multi-GPU numbers
        // match the name/VRAM-total shown; both fall back to all adapters when
        // the LUID doesn't appear in the counter instances.
        let t0 = std::time::Instant::now();
        let utilization = col.pdh.as_ref().and_then(|p| pdh_read_util(p, luid));
        let vram_used   = col.pdh.as_ref().map_or(0, |p| pdh_read_vram_used(p, luid));
        let t_pdh = t0.elapsed();

        // Logged once per change, so the log shows which adapter auto mode settled on.
        if col.logged_adapter != Some(chosen) {
            log::info!("gpu card follows adapter {chosen} ({name}); {} adapters", adapters.len());
            col.logged_adapter = Some(chosen);
        }

        let gpu = GpuSnapshot {
            name:                if !name.is_empty() { name } else { col.cached_name.clone() },
            utilization_percent: utilization,
            vram_used_bytes:     vram_used,
            vram_total_bytes:    vram_total,
            temperature_celsius: query_lhm_gpu_temp(col),
            available:           !col.adapter_descs.is_empty() || !col.cached_name.is_empty(),
            adapters,
        };
        let t_lhm = t0.elapsed();
        let cpu_temp = col.pdh.as_ref()
            .and_then(pdh_read_temp)
            .or_else(|| query_acpi_cpu_temp(col));
        // Without an LHM connection there is no query, so a timing would read as a fast success.
        let lhm = if col.lhm_conn.is_some() {
            format!("lhm wmi {:?}", t_lhm - t_pdh)
        } else {
            "lhm: not running".to_owned()
        };
        log::debug!(
            "gpu: pdh read {:?} ({} engine instances), {lhm}, cpu temp {:?}",
            t_pdh,
            col.pdh.as_ref().and_then(|p| pdh_counter_doubles(p.util_counter)).map_or(0, |v| v.len()),
            t0.elapsed() - t_lhm
        );
        let cpu_perf = col.pdh.as_ref().and_then(pdh_read_cpu_perf);
        (gpu, cpu_temp, cpu_perf)
    }

    /// `% Processor Performance` for `_Total`: 100 at base clock, above it while boosting.
    fn pdh_read_cpu_perf(pdh: &PdhGpuState) -> Option<f32> {
        if pdh.cpu_perf_counter == 0 { return None; }
        let values = pdh_counter_doubles(pdh.cpu_perf_counter)?;
        values.first().map(|(_, v)| *v as f32).filter(|v| *v > 0.0)
    }

    fn pdh_read_util(pdh: &PdhGpuState, luid: Option<&str>) -> Option<f32> {
        if pdh.util_counter == 0 { return None; }
        let values = pdh_counter_doubles(pdh.util_counter)?;
        super::busiest_engine(&values, luid)
    }

    fn pdh_read_vram_used(pdh: &PdhGpuState, luid: Option<&str>) -> u64 {
        let Some(values) = pdh_counter_doubles(pdh.vram_counter) else { return 0 };
        // Prefer the selected adapter's instance; fall back to the max across
        // all adapters when the LUID doesn't match any instance name.
        let matched = luid.and_then(|l| {
            values.iter()
                .filter(|(n, _)| n.to_ascii_lowercase().contains(l))
                .map(|(_, b)| *b as u64)
                .max()
        });
        matched.unwrap_or_else(|| values.iter().map(|(_, b)| *b as u64).max().unwrap_or(0))
    }

    // Reads thermal zone temperatures (Kelvin) and returns the best CPU estimate.
    // Prefers zones whose instance name suggests CPU/package; falls back to max of all.
    fn pdh_read_temp(pdh: &PdhGpuState) -> Option<f32> {
        if pdh.temp_counter == 0 { return None; }
        let values = pdh_counter_doubles(pdh.temp_counter)?;

        let to_celsius = |(name, k): &(String, f64)| -> Option<(bool, f32)> {
            let c = k - 273.15;
            if c <= 0.0 || c >= 150.0 { return None; }
            let is_cpu = ["cpu", "thrm", "tz0", "core", "pkg", "proc"]
                .iter()
                .any(|&kw| name.to_ascii_lowercase().contains(kw));
            Some((is_cpu, c as f32))
        };

        // Prefer CPU-labelled zones; fall back to max across all zones.
        let cpu_max = values.iter()
            .filter_map(&to_celsius)
            .filter(|(is_cpu, _)| *is_cpu)
            .map(|(_, c)| c)
            .reduce(f32::max);

        cpu_max.or_else(|| {
            values.iter()
                .filter_map(to_celsius)
                .map(|(_, c)| c)
                .reduce(f32::max)
        })
    }

    /// Returns `(instance_name, value)` pairs from the last PdhCollectQueryData.
    fn pdh_counter_doubles(counter: isize) -> Option<Vec<(String, f64)>> {
        unsafe {
            let mut buf_bytes  = 0u32;
            let mut item_count = 0u32;
            // First call with null buffer returns PDH_MORE_DATA and fills the sizes.
            PdhGetFormattedCounterArrayW(
                counter, PDH_FMT_DOUBLE, &mut buf_bytes, &mut item_count,
                None,
            );
            if item_count == 0 || buf_bytes == 0 { return None; }

            let mut buf = vec![0u8; buf_bytes as usize];
            let status = PdhGetFormattedCounterArrayW(
                counter, PDH_FMT_DOUBLE, &mut buf_bytes, &mut item_count,
                Some(buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
            );
            if status != 0 { return None; }

            let items = std::slice::from_raw_parts(
                buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
                item_count as usize,
            );
            let mut out = Vec::with_capacity(item_count as usize);
            for item in items {
                // Accept CStatus 0 (valid) and 1 (new data); anything higher is an error.
                if item.FmtValue.CStatus > 1 { continue; }
                let name = wide_ptr_to_string(item.szName.0);
                out.push((name, item.FmtValue.Anonymous.doubleValue));
            }
            Some(out)
        }
    }

    unsafe fn wide_ptr_to_string(ptr: *mut u16) -> String {
        if ptr.is_null() { return String::new(); }
        let mut len = 0usize;
        while *ptr.add(len) != 0 { len += 1; }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }

    /// Enumerate all hardware GPU adapters via DXGI, each with its pdh_luid_key.
    fn enumerate_dxgi_adapters() -> Vec<(GpuAdapter, String)> {
        use windows::Win32::Graphics::Dxgi::{
            CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_DESC1,
        };
        const SW_FLAG: u32 = 2; // DXGI_ADAPTER_FLAG_SOFTWARE
        unsafe {
            let Ok(factory): Result<IDXGIFactory1, _> = CreateDXGIFactory1() else {
                return Vec::new();
            };
            let mut adapters = Vec::new();
            let mut i = 0u32;
            loop {
                let adapter = match factory.EnumAdapters1(i) { Ok(a) => a, Err(_) => break };
                i += 1;
                let mut desc = DXGI_ADAPTER_DESC1::default();
                if adapter.GetDesc1(&mut desc).is_err() { continue; }
                if (desc.Flags & SW_FLAG) != 0 { continue; }
                let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(128);
                let name = String::from_utf16_lossy(&desc.Description[..end]);
                // PDH GPU counter instances embed the LUID as
                // "luid_0x<HighPart>_0x<LowPart>"; lowercase to match against
                // lowercased instance names.
                let luid_key = format!(
                    "luid_0x{:08x}_0x{:08x}",
                    desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart,
                );
                let key = format!("{:04x}:{:04x}:{:08x}", desc.VendorId, desc.DeviceId, desc.SubSysId);
                adapters.push((
                    GpuAdapter { name, key, dedicated_vram: desc.DedicatedVideoMemory as u64 },
                    luid_key,
                ));
            }
            adapters
        }
    }

    // Query LibreHardwareMonitor WMI bridge for GPU temperature.
    // Only works when LHM is installed and running as a local service.
    fn query_lhm_gpu_temp(col: &GpuCollector) -> Option<f32> {
        let conn = col.lhm_conn.as_ref()?;
        let rows: Vec<HashMap<String, Variant>> = conn
            .raw_query("SELECT Value, Identifier FROM Sensor WHERE SensorType='Temperature'")
            .ok()?;
        rows.iter()
            .filter_map(|r| {
                let id = match r.get("Identifier") {
                    Some(Variant::String(s)) => s.to_ascii_lowercase(),
                    _ => return None,
                };
                if !id.contains("/gpu") { return None; }
                match r.get("Value") {
                    Some(Variant::R4(v)) => Some(*v),
                    Some(Variant::R8(v)) => Some(*v as f32),
                    _ => None,
                }
            })
            .reduce(f32::max)
    }

    fn query_acpi_cpu_temp(col: &GpuCollector) -> Option<f32> {
        let conn = col.thermal_conn.as_ref()?;
        let rows: Vec<HashMap<String, Variant>> = conn
            .raw_query("SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature")
            .ok()?;
        rows.iter()
            .filter_map(|r| {
                let raw = match r.get("CurrentTemperature") {
                    Some(Variant::UI4(v)) => *v as f64,
                    Some(Variant::I4(v))  => *v as f64,
                    Some(Variant::UI8(v)) => *v as f64,
                    _ => return None,
                };
                let c = raw / 10.0 - 273.15;
                if c > 0.0 && c < 150.0 { Some(c as f32) } else { None }
            })
            .reduce(f32::max)
    }
}
