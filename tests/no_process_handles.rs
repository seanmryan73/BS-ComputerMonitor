// Author  : Sean Ryan
// Company : BagPipes

//! No code in this app opens another process.
//!
//! `Cross-Project-Anti-Patterns.md` A102 bans `OpenProcess`, `ReadProcessMemory` and the like in
//! apps that run beside anti-cheat games. This monitor runs elevated over games, and until
//! 2026-12-07 it broke the rule twice with every gate green: the FPS card opened the game to read its
//! name, and the TOP cards used sysinfo's process refresh, which opens every process with
//! `PROCESS_VM_READ` and keeps the handle. `src/procinfo.rs` replaced both. This test keeps them out.
//!
//! It scans code, not comments, because the comments that explain the rule name the banned calls.
//! sysinfo's process refreshes are listed because the open happens inside the crate, where a grep for
//! `OpenProcess` can't see it. Modelled on BS-PixelStitch `tests/no_process_handles.rs`.

use std::path::{Path, PathBuf};

/// Banned in code. `true` = a whole identifier only, so `OpenProcess` doesn't match
/// `OpenProcessToken` (this app reads its own token to show whether it is elevated).
const FORBIDDEN: [(&str, bool); 8] = [
    ("OpenProcess", true),
    ("ReadProcessMemory", true),
    ("WriteProcessMemory", true),
    ("CreateRemoteThread", true),
    // sysinfo: each of these opens every process.
    ("refresh_processes", false),
    ("refresh_all", true),
    ("ProcessesToUpdate", true),
    ("System::new_all", true),
];

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("readable source directory") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// The code part of a line: everything before a `//` comment. It would mis-split a `//` inside a
/// string, which only makes the scan see less of that line, and a banned name inside a string is
/// not a call.
fn code_part(line: &str) -> &str {
    line.split("//").next().unwrap_or("")
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `code` contains `token`, as a whole identifier when `whole` is set.
fn mentions(code: &str, token: &str, whole: bool) -> bool {
    code.match_indices(token).any(|(at, _)| {
        if !whole {
            return true;
        }
        let before = code[..at].chars().next_back();
        let after = code[at + token.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

/// Every `file:line: token` where a banned call appears in code.
fn violations(files: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (name, text) in files {
        for (number, line) in text.lines().enumerate() {
            let code = code_part(line);
            for (token, whole) in FORBIDDEN {
                if mentions(code, token, whole) {
                    found.push(format!("{name}:{}: {token}", number + 1));
                }
            }
        }
    }
    found
}

#[test]
fn no_source_file_opens_another_process() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    rust_files(&root.join("src"), &mut paths);
    assert!(paths.len() > 10, "found only {} files", paths.len());

    let files: Vec<(String, String)> = paths
        .iter()
        .map(|path| {
            let name = path.strip_prefix(root).unwrap_or(path).display().to_string();
            (name, std::fs::read_to_string(path).expect("readable source"))
        })
        .collect();

    let found = violations(&files);
    assert!(
        found.is_empty(),
        "opening another process is banned beside anti-cheat games (Cross-Project-Anti-Patterns.md A102); \
         use src/procinfo.rs:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_banned_call_in_code_is_found_and_one_in_a_comment_is_not() {
    let files = vec![
        (
            "code.rs".to_string(),
            "let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) };".to_string(),
        ),
        (
            "doc.rs".to_string(),
            "/// We never call OpenProcess here.\nlet x = 1; // nor refresh_all".to_string(),
        ),
        (
            "token.rs".to_string(),
            "OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)".to_string(),
        ),
        (
            "sysinfo.rs".to_string(),
            "sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);".to_string(),
        ),
    ];

    assert_eq!(
        violations(&files),
        vec![
            "code.rs:1: OpenProcess",
            "sysinfo.rs:1: refresh_processes",
            "sysinfo.rs:1: ProcessesToUpdate",
        ]
    );
}
