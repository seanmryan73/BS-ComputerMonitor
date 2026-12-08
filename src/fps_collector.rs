// Author  : Sean Ryan
// Company : BagPipes

//! FPS counter — ETW-based when admin (counts every DXGI Present_Stop), WGC
//! fallback when not (counts DWM-composed frames, capped to monitor refresh).

use std::sync::{Arc, RwLock};
use std::thread;

use crate::models::FpsSnapshot;

/// Stop the ETW trace session on app exit. The session is a kernel object that
/// outlives the process — without this it keeps tracing system-wide until the
/// next launch (or reboot).
pub fn shutdown() {
    inner::shutdown();
}

pub fn start(fps: Arc<RwLock<FpsSnapshot>>) {
    thread::Builder::new()
        .name("fps-collector".into())
        .spawn(move || {
            if let Err(e) = inner::run(fps) {
                log::warn!("FPS collector exited: {e:#}");
            }
        })
        .expect("failed to spawn fps thread");
}

/// Frame times kept per process for the 1% low: ~7 s at 144 fps, ~17 s at 60.
const FRAME_WINDOW: usize = 1000;

/// Fewest frames before a 1% low is reported; below that the slowest 1% is a single outlier.
const MIN_FRAMES_FOR_LOW: usize = 100;

/// "1% low" as overlays report it: the frame rate of the average of the slowest 1% of frame
/// times (at least one frame). `None` until [`MIN_FRAMES_FOR_LOW`] frames have been seen.
fn one_percent_low(frame_ms: &[f32]) -> Option<f32> {
    if frame_ms.len() < MIN_FRAMES_FOR_LOW {
        return None;
    }
    let mut sorted = frame_ms.to_vec();
    sorted.sort_unstable_by(|a, b| b.total_cmp(a));
    let k = (sorted.len() / 100).max(1);
    let mean = sorted[..k].iter().sum::<f32>() / k as f32;
    (mean > 0.0).then(|| 1000.0 / mean)
}

#[cfg_attr(not(windows), allow(dead_code))]
/// One event source's frames for one process.
struct FrameSource {
    total: u64,
    last_total: u64,
    /// The previous frame's ETW timestamp (100 ns units); 0 before the first.
    last_ts: i64,
    /// The last [`FRAME_WINDOW`] frame times in ms, from the events' own timestamps: real-time
    /// ETW delivers events in batches, so the callback's clock can't time a frame. Allocated once,
    /// when the process is first seen, so the callback never grows it.
    frame_ms: std::collections::VecDeque<f32>,
}

impl FrameSource {
    fn new() -> Self {
        Self { total: 0, last_total: 0, last_ts: 0, frame_ms: std::collections::VecDeque::with_capacity(FRAME_WINDOW) }
    }

    fn record(&mut self, ts: i64) {
        self.total += 1;
        if self.last_ts > 0 {
            let ms = (ts - self.last_ts) as f32 / 10_000.0;
            // A gap of a second or more is a pause, not a frame.
            if ms > 0.0 && ms < 1000.0 {
                if self.frame_ms.len() == FRAME_WINDOW {
                    self.frame_ms.pop_front();
                }
                self.frame_ms.push_back(ms);
            }
        }
        self.last_ts = ts;
    }
}

/// A process's frames, kept per source so a frame is counted once. A DXGI game raises DXGI's
/// `Present_Stop` for every frame and, in fullscreen or independent flip, a DxgKrnl flip too:
/// adding both (as before 2026-12-07) could double its FPS and halve its frame times. DXGI wins
/// whenever the process sends it; DxgKrnl counts the rest (Vulkan, OpenGL, DX9).
#[cfg_attr(not(windows), allow(dead_code))]
struct Presenter {
    dxgi: FrameSource,
    krnl: FrameSource,
}

impl Presenter {
    fn new() -> Self {
        Self { dxgi: FrameSource::new(), krnl: FrameSource::new() }
    }

    fn record(&mut self, from_dxgi: bool, ts: i64) {
        if from_dxgi { self.dxgi.record(ts) } else { self.krnl.record(ts) }
    }

    fn counted(&self) -> &FrameSource {
        if self.dxgi.total > 0 { &self.dxgi } else { &self.krnl }
    }

    /// Frames counted since the last call.
    fn take_delta(&mut self) -> u64 {
        let c = self.counted();
        let delta = c.total.saturating_sub(c.last_total);
        self.dxgi.last_total = self.dxgi.total;
        self.krnl.last_total = self.krnl.total;
        delta
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_seen_by_both_sources_counts_once() {
        let mut p = Presenter::new();
        for i in 1..=10_i64 {
            let ts = i * 100_000; // 10 ms apart
            p.record(true, ts);
            p.record(false, ts + 500);
        }
        assert_eq!(p.take_delta(), 10, "DXGI only, not 20");
        assert!(p.counted().frame_ms.iter().all(|&ms| (ms - 10.0).abs() < 0.01));
        assert_eq!(p.take_delta(), 0);

        let mut vulkan = Presenter::new();
        for i in 1..=5_i64 {
            vulkan.record(false, i * 100_000);
        }
        assert_eq!(vulkan.take_delta(), 5, "no DXGI events: DxgKrnl counts");
    }

    #[test]
    fn one_percent_low_is_the_rate_of_the_slowest_frames() {
        let mut frames = vec![16.7_f32; 99];
        frames.push(50.0);
        let low = one_percent_low(&frames).unwrap();
        assert!((low - 20.0).abs() < 0.01, "got {low}");

        // 1000 frames: the slowest 10 are averaged.
        let mut frames = vec![10.0_f32; 990];
        frames.extend([20.0_f32; 5]);
        frames.extend([30.0_f32; 5]);
        assert!((one_percent_low(&frames).unwrap() - 40.0).abs() < 0.01);
    }

    #[test]
    fn one_percent_low_waits_for_enough_frames() {
        assert_eq!(one_percent_low(&[16.7; 99]), None);
        assert_eq!(one_percent_low(&[]), None);
    }
}

// ── Windows implementation ────────────────────────────────────────────────────

#[cfg(windows)]
mod inner {
    use std::{
        collections::HashMap,
        ffi::c_void,
        sync::{Arc, RwLock},
        thread,
        time::{Duration, Instant},
    };

    use parking_lot::Mutex;
    use windows::{
        core::{GUID, PCWSTR, PWSTR},
        Win32::{
            Foundation::WIN32_ERROR,
            System::Diagnostics::Etw::{
                CloseTrace, ControlTraceW, EnableTraceEx2, OpenTraceW, ProcessTrace,
                StartTraceW, CONTROLTRACE_HANDLE, EVENT_RECORD, EVENT_TRACE_CONTROL,
                EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES, PROCESSTRACE_HANDLE,
            },
        },
    };

    use crate::models::FpsSnapshot;

    // ── ETW constants ─────────────────────────────────────────────────────────

    const WNODE_FLAG_TRACED_GUID: u32 = 0x0002_0000;
    const EVENT_TRACE_REAL_TIME_MODE: u32 = 0x0000_0100;
    const TRACE_LEVEL_INFORMATION: u8 = 4;
    const PROCESS_TRACE_MODE_REAL_TIME: u32 = 0x0000_0100;
    const PROCESS_TRACE_MODE_EVENT_RECORD: u32 = 0x1000_0000;

    // ── Provider GUIDs ────────────────────────────────────────────────────────

    // Microsoft-Windows-DXGI  {CA11C036-0102-4A2D-A6AD-F03CFED5D3C9}
    const DXGI_GUID: GUID = GUID::from_values(
        0xCA11_C036, 0x0102, 0x4A2D,
        [0xA6, 0xAD, 0xF0, 0x3C, 0xFE, 0xD5, 0xD3, 0xC9],
    );
    // Microsoft-Windows-DxgKrnl  {802EC45A-1E99-4B83-9920-87C98277BA9D}
    const DXGKRNL_GUID: GUID = GUID::from_values(
        0x802E_C45A, 0x1E99, 0x4B83,
        [0x99, 0x20, 0x87, 0xC9, 0x82, 0x77, 0xBA, 0x9D],
    );


    // ── Present tracking ──────────────────────────────────────────────────────

    struct PresentEntry {
        /// Filled in by the publishing loop, never in the callback; empty until then.
        name: String,
        frames: super::Presenter,
        last_sample: Instant,
        last_present: Instant,
    }

    struct EtwState {
        presents: Mutex<HashMap<u32, PresentEntry>>,
        own_pid: u32,
        /// Every callback, kept or not — logged at debug to watch the event volume.
        events: std::sync::atomic::AtomicU64,
    }

    // Called on the ProcessTrace thread — must be fast.
    unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
        if record.is_null() {
            return;
        }
        let r = &*record;
        let state = &*(r.UserContext as *const EtwState);
        state.events.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        let pid = r.EventHeader.ProcessId;
        if pid == 0 || pid == 4 {
            return;
        }

        let opcode = r.EventHeader.EventDescriptor.Opcode;
        let task   = r.EventHeader.EventDescriptor.Task;

        // Two event sources; Presenter counts each frame once:
        // 1. DXGI Present_Stop (task 9, opcode 2): every Present() of a DXGI game.
        // 2. DxgKrnl Flip_Stop / FlipMPO_Stop (opcode 2): flips, the only events a non-DXGI
        //    game (Vulkan, OpenGL, DX9) raises. Counted only for a process that sends no DXGI.
        let is_present = if r.EventHeader.ProviderId == DXGI_GUID {
            opcode == 2 && task == 9
        } else if r.EventHeader.ProviderId == DXGKRNL_GUID {
            // Flip_Stop / FlipMPO_Stop = opcode 2; task 3=Flip, 17=MMIOFlip, 143=FlipMPO, 144=MMIOFlipMPO, 151=IndependentFlip
            opcode == 2 && matches!(task, 3 | 17 | 143 | 144 | 151)
        } else {
            false
        };

        if !is_present {
            return;
        }

        if pid == state.own_pid {
            return;
        }
        let now = Instant::now();
        let from_dxgi = r.EventHeader.ProviderId == DXGI_GUID;
        let mut map = state.presents.lock();
        // No process is opened here: the name comes later from the process list, which opens none.
        let e = map.entry(pid).or_insert_with(|| PresentEntry {
            name: String::new(),
            frames: super::Presenter::new(),
            last_sample: now,
            last_present: now,
        });
        e.last_present = now;
        e.frames.record(from_dxgi, r.EventHeader.TimeStamp);
    }

    /// Names presenters seen since the last call, outside the callback and the lock.
    fn name_new_presenters(state: &EtwState) {
        let unnamed: Vec<u32> =
            state.presents.lock().iter().filter(|(_, e)| e.name.is_empty()).map(|(&pid, _)| pid).collect();
        if unnamed.is_empty() {
            return;
        }
        let names = crate::procinfo::names().unwrap_or_default();
        let mut map = state.presents.lock();
        for pid in unnamed {
            if let Some(e) = map.get_mut(&pid) {
                e.name = names.get(&pid).cloned().unwrap_or_else(|| pid.to_string());
            }
        }
    }

    // ── ETW session helpers ───────────────────────────────────────────────────

    fn session_name_wide() -> Vec<u16> {
        "BSMonitorFps\0".encode_utf16().collect()
    }

    fn kill_session() {
        let name = session_name_wide();
        let sz = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + name.len() * 2;
        let mut buf = vec![0u8; sz];
        let p = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        unsafe {
            (*p).Wnode.BufferSize = sz as u32;
            (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            let _ = ControlTraceW(
                CONTROLTRACE_HANDLE::default(),
                PCWSTR(name.as_ptr()),
                p,
                EVENT_TRACE_CONTROL(1), // EVENT_TRACE_CONTROL_STOP
            );
        }
    }

    fn create_session() -> anyhow::Result<CONTROLTRACE_HANDLE> {
        kill_session();

        let name = session_name_wide();
        let name_bytes: Vec<u8> = name.iter().flat_map(|w| w.to_le_bytes()).collect();
        let sz = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + name_bytes.len();
        let mut buf = vec![0u8; sz];
        let p = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
        unsafe {
            (*p).Wnode.BufferSize = sz as u32;
            (*p).Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            (*p).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            (*p).LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
            std::ptr::copy_nonoverlapping(
                name_bytes.as_ptr(),
                buf.as_mut_ptr()
                    .add(std::mem::size_of::<EVENT_TRACE_PROPERTIES>()),
                name_bytes.len(),
            );
        }
        let mut handle = CONTROLTRACE_HANDLE::default();
        let rc = unsafe { StartTraceW(&mut handle, PCWSTR(name.as_ptr()), p) };
        if rc != WIN32_ERROR(0) {
            anyhow::bail!("StartTraceW error {:?}", rc);
        }
        Ok(handle)
    }

    fn enable_providers(session: CONTROLTRACE_HANDLE) {
        unsafe {
            // DXGI — all events; callback filters to Present_Stop (task 9, opcode 2)
            let _ = EnableTraceEx2(
                session,
                &DXGI_GUID,
                1, // EVENT_CONTROL_CODE_ENABLE_PROVIDER
                TRACE_LEVEL_INFORMATION,
                u64::MAX,
                0,
                0,
                None,
            );
            // DxgKrnl — PresentHistogram keyword (0x40000) enables flip events.
            // Flip/MMIOFlip/IndependentFlip Stop events (opcode 2) fire once per completed flip.
            // Matches C# EtwCollectorService: keyword 0x40000, filters Flip_Stop / FlipMPO_Stop.
            let _ = EnableTraceEx2(
                session,
                &DXGKRNL_GUID,
                1, // EVENT_CONTROL_CODE_ENABLE_PROVIDER
                TRACE_LEVEL_INFORMATION,
                0x4_0000u64, // 0x40000 = PresentHistogram
                0,
                0,
                None,
            );
        }
    }

    // ── ETW run loop ──────────────────────────────────────────────────────────

    fn run_etw(shared: Arc<RwLock<FpsSnapshot>>) -> anyhow::Result<()> {
        let session = create_session()?;

        let state = Arc::new(EtwState {
            presents: Mutex::new(HashMap::new()),
            own_pid: std::process::id(),
            events: std::sync::atomic::AtomicU64::new(0),
        });
        // Leak an Arc ref for the callback's UserContext; reclaimed when ProcessTrace exits.
        let ctx = Arc::into_raw(Arc::clone(&state)) as *mut c_void;

        enable_providers(session);

        let trace: PROCESSTRACE_HANDLE = {
            let mut name = session_name_wide();
            let mut lf = EVENT_TRACE_LOGFILEW::default();
            unsafe {
                lf.LoggerName = PWSTR(name.as_mut_ptr());
                lf.Anonymous1.ProcessTraceMode =
                    PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
                lf.Anonymous2.EventRecordCallback = Some(on_event);
                lf.Context = ctx;
                OpenTraceW(&mut lf)
            }
        };
        // INVALID_PROCESSTRACE_HANDLE = 0xFFFF_FFFF_FFFF_FFFF
        if trace.Value == u64::MAX {
            unsafe {
                drop(Arc::from_raw(ctx as *const EtwState));
            }
            anyhow::bail!("OpenTraceW failed");
        }

        // ctx is *mut c_void (not Send); convert to usize for the thread boundary.
        // trace is PROCESSTRACE_HANDLE { Value: u64 } which is Send.
        let ctx_addr = ctx as usize;
        thread::Builder::new()
            .name("fps-etw-pt".into())
            .spawn(move || unsafe {
                let _ = ProcessTrace(&[trace], None, None);
                let _ = CloseTrace(trace);
                drop(Arc::from_raw(ctx_addr as *const EtwState));
            })
            .expect("spawn fps-etw-pt");

        // Publish FPS every second, preferring the foreground app PID so the
        // card reflects what the user is actively running.
        loop {
            thread::sleep(Duration::from_secs(1));
            let events = state.events.swap(0, std::sync::atomic::Ordering::Relaxed);
            log::debug!("etw: {events} events/s");
            name_new_presenters(&state);
            let now = Instant::now();
            let fg_pid = foreground_pid(unsafe { GetForegroundWindow() })
                .filter(|&pid| pid != state.own_pid);

            let (top_fps, top_name, frames) = {
                let mut map = state.presents.lock();

                let mut best: f32 = 0.0;
                let mut best_name = String::new();
                let mut best_pid = 0u32;
                let mut fg_seen = false;
                let mut fg_fps: f32 = 0.0;
                let mut fg_name = String::new();

                for (&pid, entry) in map.iter_mut() {
                    let elapsed = now.duration_since(entry.last_sample).as_secs_f32();
                    if elapsed < 0.1 {
                        continue;
                    }
                    let delta = entry.frames.take_delta();
                    let fps = (delta as f32 / elapsed).min(9999.0);
                    entry.last_sample = now;

                    if Some(pid) == fg_pid {
                        fg_seen = true;
                        fg_fps = fps;
                        fg_name = entry.name.clone();
                    }

                    if fps > best {
                        best = fps;
                        best_name = entry.name.clone();
                        best_pid = pid;
                    }
                }

                // Evict processes quiet for 5+ seconds
                map.retain(|_, e| now.duration_since(e.last_present) < Duration::from_secs(5));

                let (fps, name, pid) = match fg_pid {
                    Some(pid) if fg_seen => (fg_fps, fg_name, pid),
                    Some(_) => (0.0, String::new(), 0),
                    None => (best, best_name, best_pid),
                };
                // Copied out so the percentile work happens after the lock is released.
                let frames: Vec<f32> =
                    map.get(&pid).map(|e| e.frames.counted().frame_ms.iter().copied().collect()).unwrap_or_default();
                (fps, name, frames)
            };
            let low = if top_fps > 1.0 { super::one_percent_low(&frames) } else { None };

            if let Ok(mut g) = shared.write() {
                g.fps = top_fps;
                g.active = top_fps > 1.0;
                g.window_title = if top_fps > 1.0 { top_name } else { String::new() };
                g.low_1pct_fps = low;
            }
        }
    }

    fn foreground_pid(hwnd: windows::Win32::Foundation::HWND) -> Option<u32> {
        if hwnd.0 == 0 {
            return None;
        }
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)); }
        if pid == 0 { None } else { Some(pid) }
    }

    // ── WGC fallback ──────────────────────────────────────────────────────────

    use std::sync::atomic::{AtomicU32, Ordering};
    use windows::{
        core::{factory, IInspectable, Interface},
        Foundation::TypedEventHandler,
        Graphics::{
            Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
            DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
            SizeInt32,
        },
        Win32::{
            Graphics::{
                Direct3D::D3D_DRIVER_TYPE_HARDWARE,
                Direct3D11::{
                    D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
                    ID3D11Device,
                },
                Dxgi::IDXGIDevice,
            },
            System::WinRT::{
                Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
                Graphics::Capture::IGraphicsCaptureItemInterop,
            },
            UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId},
        },
    };

    struct WgcSession {
        _wgc: GraphicsCaptureSession,
        _pool: Direct3D11CaptureFramePool,
        _token: windows::Foundation::EventRegistrationToken,
        frames: Arc<AtomicU32>,
        title: String,
    }

    impl Drop for WgcSession {
        fn drop(&mut self) {
            // Explicitly end the capture — dropping only releases COM refs;
            // Close() is the documented way to stop the session promptly.
            let _ = self._pool.RemoveFrameArrived(self._token);
            let _ = self._wgc.Close();
            let _ = self._pool.Close();
        }
    }

    fn run_wgc(shared: Arc<RwLock<FpsSnapshot>>) -> anyhow::Result<()> {
        let d3d = wgc_device()?;
        let mut active: Option<WgcSession> = None;
        let mut last_hwnd = windows::Win32::Foundation::HWND::default();
        let mut fps_tick = Instant::now();

        loop {
            thread::sleep(Duration::from_secs(1));

            let fg = unsafe { GetForegroundWindow() };
            if fg != last_hwnd {
                active = None;
                last_hwnd = fg;
                if fg.0 != 0 && foreground_pid(fg).is_some_and(|pid| pid != std::process::id()) {
                    match wgc_start(&d3d, fg) {
                        Ok(s) => {
                            active = Some(s);
                            fps_tick = Instant::now();
                        }
                        Err(e) => log::debug!("WGC skip: {e}"),
                    }
                }
            }

            let elapsed = fps_tick.elapsed();
            if elapsed >= Duration::from_millis(900) {
                match &active {
                    Some(s) => {
                        let count = s.frames.swap(0, Ordering::Relaxed);
                        let fps = count as f32 / elapsed.as_secs_f32();
                        fps_tick = Instant::now();
                        if let Ok(mut g) = shared.write() {
                            g.fps = fps;
                            g.window_title = s.title.clone();
                            g.active = fps > 1.0;
                        }
                    }
                    None => {
                        if let Ok(mut g) = shared.write() {
                            g.fps = 0.0;
                            g.active = false;
                            g.window_title.clear();
                        }
                    }
                }
            }
        }
    }

    fn wgc_start(
        d3d: &IDirect3DDevice,
        hwnd: windows::Win32::Foundation::HWND,
    ) -> windows::core::Result<WgcSession> {
        let interop: IGraphicsCaptureItemInterop =
            factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(hwnd) }?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            d3d,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            1,
            SizeInt32 { Width: 2, Height: 2 },
        )?;
        let frames = Arc::new(AtomicU32::new(0));
        let frames_cb = Arc::clone(&frames);
        let token = pool.FrameArrived(
            &TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(
                move |p: &Option<Direct3D11CaptureFramePool>, _: &Option<IInspectable>| {
                    if let Some(p) = p {
                        let _ = p.TryGetNextFrame().map(|f| f.Close());
                    }
                    frames_cb.fetch_add(1, Ordering::Relaxed);
                    Ok(())
                },
            ),
        )?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsBorderRequired(false);
        session.StartCapture()?;
        Ok(WgcSession {
            _wgc: session,
            _pool: pool,
            _token: token,
            frames,
            title: wgc_title(hwnd),
        })
    }

    fn wgc_device() -> anyhow::Result<IDirect3DDevice> {
        let mut raw: Option<ID3D11Device> = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut raw),
                None,
                None,
            )?;
        }
        let dxgi: IDXGIDevice = raw.ok_or_else(|| anyhow::anyhow!("D3D11 device creation failed"))?.cast()?;
        let ins = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)? };
        Ok(ins.cast::<IDirect3DDevice>()?)
    }

    fn wgc_title(hwnd: windows::Win32::Foundation::HWND) -> String {
        let mut buf = vec![0u16; 256];
        let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    // ── Entry point ───────────────────────────────────────────────────────────

    pub fn shutdown() {
        kill_session();
    }

    pub fn run(shared: Arc<RwLock<FpsSnapshot>>) -> anyhow::Result<()> {
        match run_etw(Arc::clone(&shared)) {
            Ok(()) => Ok(()),
            Err(e) => {
                log::warn!("ETW FPS unavailable ({e}), using WGC fallback");
                run_wgc(shared)
            }
        }
    }
}

// ── Non-Windows stub ──────────────────────────────────────────────────────────

#[cfg(not(windows))]
mod inner {
    use std::sync::{Arc, RwLock};
    use crate::models::FpsSnapshot;
    pub fn run(_: Arc<RwLock<FpsSnapshot>>) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn shutdown() {}
}
