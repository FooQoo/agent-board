//! The process table and process trees on Windows: process handles, the Tool Help snapshot, and
//! `taskkill` for a whole tree.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::{Inspected, Lineage};

/// The exit code `GetExitCodeProcess` reports while a process runs.
const STILL_ACTIVE: u32 = 259;
/// The child gets a process group of its own, so a Ctrl+C of this console does not reach it.
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
/// The child gets a console of its own that is never shown, so neither it nor the console
/// programs it starts open a window, and closing this console does not end it.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The error `OpenProcess` gives for a process that exists but this user may not open.
const ERROR_ACCESS_DENIED: i32 = 5;

/// An open process handle, closed when dropped.
struct Process(HANDLE);

impl Process {
    fn open(pid: u32) -> std::io::Result<Self> {
        // SAFETY: OpenProcess only opens a handle; a null handle is an error.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self(handle))
    }

    /// The time the process was created, in 100-nanosecond intervals since 1601.
    fn created(&self) -> Option<u64> {
        let mut created = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut exited = created;
        let mut kernel = created;
        let mut user = created;
        // SAFETY: the handle is open and every pointer is to a local FILETIME.
        let ok =
            unsafe { GetProcessTimes(self.0, &mut created, &mut exited, &mut kernel, &mut user) };
        (ok != 0)
            .then(|| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
    }

    fn running(&self) -> bool {
        let mut code = 0u32;
        // SAFETY: the handle is open and `code` is a local.
        let ok = unsafe { GetExitCodeProcess(self.0, &mut code) };
        ok != 0 && code == STILL_ACTIVE
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `open` and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

pub(super) fn inspect(pid: u32) -> Option<Inspected> {
    let process = Process::open(pid).ok()?;
    let created = process.created()?;
    Some(Inspected {
        fingerprint: format!("{pid}:{created}"),
        // A process that has exited but whose handle is still held by someone is not alive.
        zombie: !process.running(),
    })
}

pub(super) fn table_readable() -> bool {
    inspect(std::process::id()).is_some()
}

pub(super) fn exists(pid: u32) -> bool {
    match Process::open(pid) {
        Ok(process) => process.running(),
        Err(error) => error.raw_os_error() == Some(ERROR_ACCESS_DENIED),
    }
}

/// One process of the Tool Help snapshot.
struct Entry {
    parent: u32,
    exe: String,
}

fn entry(pid: u32) -> Option<Entry> {
    // SAFETY: the snapshot handle is checked and closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return None;
    }
    // SAFETY: PROCESSENTRY32W is plain data; dwSize is set as the API asks.
    let mut row: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    row.dwSize = u32::try_from(std::mem::size_of::<PROCESSENTRY32W>()).unwrap_or(0);
    let mut found = None;
    // SAFETY: the snapshot is open and `row` is a valid PROCESSENTRY32W.
    let mut more = unsafe { Process32FirstW(snapshot, &mut row) } != 0;
    while more {
        if row.th32ProcessID == pid {
            let end = row
                .szExeFile
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(row.szExeFile.len());
            found = Some(Entry {
                parent: row.th32ParentProcessID,
                exe: String::from_utf16_lossy(&row.szExeFile[..end]),
            });
            break;
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &mut row) } != 0;
    }
    // SAFETY: the snapshot was opened above and is closed once.
    unsafe { CloseHandle(snapshot) };
    found
}

pub(super) fn lineage(pid: u32) -> Option<Lineage> {
    let found = entry(pid)?;
    // The parent id of a process outlives the parent, and a later process may reuse it: a
    // parent that started after its child is not its parent.
    let parent = Some(found.parent)
        .filter(|parent| *parent > 0 && *parent != pid)
        .filter(|parent| started_before(*parent, pid));
    Some(Lineage {
        parent,
        arguments: found.exe.clone(),
        command: found.exe,
    })
}

fn started_before(parent: u32, child: u32) -> bool {
    let created = |pid| Process::open(pid).ok().and_then(|p| p.created());
    match (created(parent), created(child)) {
        (Some(parent), Some(child)) => parent <= child,
        _ => true,
    }
}

/// Windows has no interrupt for a process outside this console. `taskkill` without `/F` asks
/// the windows of the tree to close; a program that has none is ended by `kill_group` after
/// the grace period.
pub(super) fn interrupt_group(pid: u32) {
    taskkill(pid, false);
}

pub(super) fn terminate_group(pid: u32) {
    taskkill(pid, false);
}

pub(super) fn kill_group(pid: u32) {
    taskkill(pid, true);
}

/// Ends the process and every process it started, by the parent ids of the process table.
fn taskkill(pid: u32, force: bool) {
    let mut command = Command::new("taskkill");
    command.args(["/PID", &pid.to_string(), "/T"]);
    if force {
        command.arg("/F");
    }
    let _ = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

pub(super) fn own_group(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
}

pub(super) fn detach(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
}
