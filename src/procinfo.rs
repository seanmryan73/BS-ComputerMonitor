// Author  : Sean Ryan
// Company : BagPipes

//! The process list, read without opening a single process.
//!
//! One `NtQuerySystemInformation(SystemProcessInformation)` call returns every process's pid, exe
//! name, CPU times and working set. Task Manager reads the same thing. Until 2026-12-07 the TOP
//! cards used sysinfo, which opens every process with `PROCESS_VM_READ` and keeps the handle, and
//! the FPS card opened the game itself to read its name. EAC and BattlEye flag exactly that (vault
//! Cross-Project-Anti-Patterns A102), and the release build runs elevated next to games, so those
//! opens succeeded. `tests/no_process_handles.rs` keeps them out.

use std::collections::HashMap;
use std::time::Instant;

/// One process as the kernel lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcRow {
    pub pid: u32,
    /// Image name as Windows lists it (`chrome.exe`); empty for the idle process.
    pub name: String,
    /// 100 ns units; tells a reused pid from the process that had it before.
    pub create_time: i64,
    /// Kernel + user time, 100 ns units.
    pub cpu_time: i64,
    pub working_set: u64,
}

/// `name` without a trailing `.exe`, in any case.
pub fn strip_exe(name: String) -> String {
    match name.len().checked_sub(4) {
        Some(i) if name.is_char_boundary(i) && name[i..].eq_ignore_ascii_case(".exe") => name[..i].to_owned(),
        _ => name,
    }
}

/// Percent of one core from a CPU-time delta (100 ns units) over `wall_secs` of real time.
pub fn cpu_pct_per_core(delta_100ns: i64, wall_secs: f64) -> f32 {
    if wall_secs <= 0.0 || delta_100ns <= 0 {
        return 0.0;
    }
    (delta_100ns as f64 / (wall_secs * 1e7) * 100.0) as f32
}

/// Turns successive process lists into each process's CPU use since the previous list.
#[derive(Default)]
pub struct CpuSampler {
    /// pid -> (create_time, cpu_time) from the previous list.
    prev: HashMap<u32, (i64, i64)>,
    prev_at: Option<Instant>,
}

impl CpuSampler {
    /// Forget the previous list, so the next sample has nothing to compare with.
    pub fn reset(&mut self) {
        self.prev.clear();
        self.prev_at = None;
    }

    /// `(pid, name, percent of one core, working set)` rows, and whether the CPU figures mean
    /// anything: not on the first sample after a reset. A pid seen for the first time, or reused
    /// by a new process, reads 0 for this sample.
    pub fn sample(&mut self, rows: Vec<ProcRow>, now: Instant) -> (Vec<(u32, String, f32, u64)>, bool) {
        let wall = self.prev_at.map(|t| now.duration_since(t).as_secs_f64());
        let mut next = HashMap::with_capacity(rows.len());
        let out = rows
            .into_iter()
            .map(|r| {
                let cpu = match (wall, self.prev.get(&r.pid)) {
                    (Some(w), Some(&(created, before))) if created == r.create_time => {
                        cpu_pct_per_core(r.cpu_time - before, w)
                    }
                    _ => 0.0,
                };
                next.insert(r.pid, (r.create_time, r.cpu_time));
                (r.pid, r.name, cpu, r.working_set)
            })
            .collect();
        self.prev = next;
        self.prev_at = Some(now);
        (out, wall.is_some())
    }
}

/// pid -> exe name without `.exe`, for naming the process behind a frame. `None` when the list
/// could not be read.
pub fn names() -> Option<HashMap<u32, String>> {
    Some(list()?.into_iter().map(|r| (r.pid, strip_exe(r.name))).collect())
}

/// `SYSTEM_PROCESS_INFORMATION` up to `WorkingSetSize`, as documented in `winternl.h` and phnt.
/// The `windows` crate's version hides the CPU times inside a reserved array.
#[cfg(windows)]
#[repr(C)]
#[allow(dead_code)] // the layout needs every field; only some are read
struct RawProc {
    next_entry_offset: u32,
    number_of_threads: u32,
    working_set_private_size: i64,
    hard_fault_count: u32,
    number_of_threads_high_watermark: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    name_len: u16, // UNICODE_STRING: bytes, not characters
    name_max: u16,
    name_buf: *const u16,
    base_priority: i32,
    unique_process_id: usize,
    inherited_from_unique_process_id: usize,
    handle_count: u32,
    session_id: u32,
    unique_process_key: usize,
    peak_virtual_size: usize,
    virtual_size: usize,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
}

/// Every process, from one kernel call that opens none of them. `None` if the call fails.
#[cfg(windows)]
pub fn list() -> Option<Vec<ProcRow>> {
    use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
    const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;

    // u64 words keep the buffer 8-byte aligned for RawProc. 512 KB holds ~400 processes.
    let mut buf: Vec<u64> = vec![0; 64 * 1024];
    let mut tries = 0;
    loop {
        let bytes = u32::try_from(buf.len() * 8).ok()?;
        let mut needed = 0u32;
        // SAFETY: `buf` is writable for `bytes` bytes and outlives the call.
        let status =
            unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr().cast(), bytes, &mut needed) };
        if status.0 == STATUS_INFO_LENGTH_MISMATCH && tries < 5 {
            // Processes can start between the two calls, so leave room to spare.
            buf = vec![0; (needed as usize + 64 * 1024) / 8 + 1];
            tries += 1;
            continue;
        }
        if status.0 < 0 {
            log::debug!("NtQuerySystemInformation failed: {:#x}", status.0);
            return None;
        }
        break;
    }

    let base = buf.as_ptr().cast::<u8>();
    let len = buf.len() * 8;
    let mut out = Vec::with_capacity(512);
    let mut off = 0usize;
    while off + std::mem::size_of::<RawProc>() <= len {
        // SAFETY: the kernel wrote a chain of 8-aligned entries into `buf`, each followed by its
        // threads; `off` stays inside `buf` (checked above) and the name points into it too.
        let p = unsafe { &*base.add(off).cast::<RawProc>() };
        let name = if p.name_buf.is_null() || p.name_len == 0 {
            String::new()
        } else {
            let chars = unsafe { std::slice::from_raw_parts(p.name_buf, usize::from(p.name_len) / 2) };
            String::from_utf16_lossy(chars)
        };
        out.push(ProcRow {
            pid: p.unique_process_id as u32,
            name,
            create_time: p.create_time,
            cpu_time: p.kernel_time.saturating_add(p.user_time),
            working_set: p.working_set_size as u64,
        });
        if p.next_entry_offset == 0 {
            break;
        }
        off += p.next_entry_offset as usize;
    }
    Some(out)
}

#[cfg(not(windows))]
pub fn list() -> Option<Vec<ProcRow>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn row(pid: u32, create: i64, cpu: i64) -> ProcRow {
        ProcRow {
            pid,
            name: format!("p{pid}.exe"),
            create_time: create,
            cpu_time: cpu,
            working_set: 1,
        }
    }

    #[test]
    fn cpu_is_the_time_used_between_two_lists() {
        let mut s = CpuSampler::default();
        let t0 = Instant::now();
        let (_, valid) = s.sample(vec![row(10, 1, 0), row(11, 1, 0)], t0);
        assert!(!valid, "nothing to compare the first list with");

        // One second later: pid 10 used half a core; pid 11 was replaced by a new process.
        let (rows, valid) = s.sample(
            vec![row(10, 1, 5_000_000), row(11, 2, 9_000_000)],
            t0 + Duration::from_secs(1),
        );
        assert!(valid);
        assert!((rows[0].2 - 50.0).abs() < 0.01, "got {}", rows[0].2);
        assert_eq!(rows[1].2, 0.0, "a reused pid starts again from zero");

        s.reset();
        let (_, valid) = s.sample(vec![row(10, 1, 6_000_000)], t0 + Duration::from_secs(2));
        assert!(!valid, "after a reset the old times are not compared");
    }

    #[test]
    fn exe_is_stripped_in_any_case() {
        assert_eq!(strip_exe("chrome.exe".into()), "chrome");
        assert_eq!(strip_exe("Code.EXE".into()), "Code");
        assert_eq!(strip_exe("System".into()), "System");
        assert_eq!(strip_exe("é".into()), "é");
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn the_layout_matches_the_documented_offsets() {
        use std::mem::offset_of;
        // x64 offsets from phnt's SYSTEM_PROCESS_INFORMATION.
        assert_eq!(offset_of!(RawProc, create_time), 0x20);
        assert_eq!(offset_of!(RawProc, user_time), 0x28);
        assert_eq!(offset_of!(RawProc, kernel_time), 0x30);
        assert_eq!(offset_of!(RawProc, name_len), 0x38);
        assert_eq!(offset_of!(RawProc, name_buf), 0x40);
        assert_eq!(offset_of!(RawProc, unique_process_id), 0x50);
        assert_eq!(offset_of!(RawProc, working_set_size), 0x90);
    }

    #[cfg(windows)]
    #[test]
    fn the_list_finds_this_process_by_name_and_memory() {
        let rows = list().expect("process list");
        assert!(rows.len() > 10, "only {} processes", rows.len());
        let me = rows
            .iter()
            .find(|r| r.pid == std::process::id())
            .expect("own pid listed");
        assert!(me.name.to_ascii_lowercase().ends_with(".exe"), "name {:?}", me.name);
        assert!(me.working_set > 1 << 20, "working set {}", me.working_set);
        assert!(me.create_time > 0 && me.cpu_time >= 0);
    }
}
