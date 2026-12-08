//! The process table and process trees on Windows: process handles, the Tool Help snapshot, and
//! `taskkill` for a whole tree.

use std::collections::HashMap;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JobObjectBasicAccountingInformation, OpenJobObjectW, QueryInformationJobObject,
    TerminateJobObject,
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
/// The access rights a job is opened with: end it, and ask how many processes it holds.
const JOB_OBJECT_TERMINATE: u32 = 0x0008;
const JOB_OBJECT_QUERY: u32 = 0x0004;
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

/// Ends the job of the process, which holds every process of the tree, grandchildren whose
/// parent has already exited included; `taskkill` follows up for a process that never got into
/// the job (one started before it was assigned, or one this server did not start).
pub(super) fn kill_group(pid: u32) {
    end_job(pid);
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

/// A job object handle, closed when dropped.
struct Job(HANDLE);

// SAFETY: a job object handle is a kernel handle, valid on every thread of the process.
unsafe impl Send for Job {}

impl Job {
    /// The number of processes that are still in the job.
    fn active(&self) -> Option<u32> {
        let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: the handle is open and `info` is the structure the class asks for.
        let ok = unsafe {
            QueryInformationJobObject(
                self.0,
                JobObjectBasicAccountingInformation,
                std::ptr::from_mut(&mut info).cast(),
                u32::try_from(std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>())
                    .unwrap_or(0),
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(info.ActiveProcesses)
    }

    fn terminate(&self) {
        // SAFETY: the handle is open; the exit code is the one `taskkill /F` gives.
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `CreateJobObjectW` or `OpenJobObjectW` and is
        // closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// The jobs of the processes this server started, by process id.
fn jobs() -> &'static Mutex<HashMap<u32, Job>> {
    static JOBS: OnceLock<Mutex<HashMap<u32, Job>>> = OnceLock::new();
    JOBS.get_or_init(Mutex::default)
}

/// The name of the job of a process, so a later server process can open it again.
fn job_name(pid: u32) -> Vec<u16> {
    format!("Local\\{}-job-{pid}", crate::brand::ID)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect()
}

/// Starts the child as `own_group` does and puts it into a job object of its own. The job is
/// not set to end with its last handle, so a child outlives a restart of this server, as it
/// does on unix. A job that cannot be made is not an error: `kill_group` falls back to
/// `taskkill`.
pub(super) fn spawn_group(command: &mut Command) -> std::io::Result<Child> {
    let child = own_group(command).spawn()?;
    let name = job_name(child.id());
    // SAFETY: no security attributes; the name is a null-terminated UTF-16 string.
    let handle = unsafe { CreateJobObjectW(std::ptr::null(), name.as_ptr()) };
    if handle.is_null() {
        return Ok(child);
    }
    let job = Job(handle);
    // SAFETY: both handles are open; the child's handle has every right.
    if unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) } == 0 {
        return Ok(child);
    }
    if let Ok(mut held) = jobs().lock() {
        // A job whose processes are all gone is of no use any more.
        held.retain(|_, job| job.active().is_none_or(|active| active > 0));
        held.insert(child.id(), job);
    }
    Ok(child)
}

/// Ends every process in the job of `pid`: the one this server holds, or else the one the
/// name leads to (a child of an earlier server process).
fn end_job(pid: u32) {
    let held = jobs().lock().ok().and_then(|mut held| held.remove(&pid));
    if let Some(job) = held {
        job.terminate();
        return;
    }
    let name = job_name(pid);
    // SAFETY: the name is a null-terminated UTF-16 string; a null handle is no such job.
    let handle =
        unsafe { OpenJobObjectW(JOB_OBJECT_TERMINATE | JOB_OBJECT_QUERY, 0, name.as_ptr()) };
    if !handle.is_null() {
        Job(handle).terminate();
    }
}

pub(super) fn detach(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
}
