//! The requests a command sends to the running server process: stop, or stop counting idle
//! time (`serve -d` while an automatic server runs).
//!
//! On unix a request is a signal (SIGTERM and SIGUSR1). Windows has no signals a process can
//! send another, so the server makes one named event per request in this session's namespace,
//! named with its process id, and the command sets it.

use tokio::sync::mpsc::UnboundedReceiver;

/// A request to the running server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Shut down, as on Ctrl+C.
    Stop,
    /// Stop counting idle time: the server is manual from now on.
    Manual,
}

/// Sends `request` to the server process `pid`.
pub fn send(pid: u32, request: Request) -> std::io::Result<()> {
    imp::send(pid, request)
}

/// Starts listening for `request` to this process. Each request that arrives is one message on
/// the receiver. Call it inside the Tokio runtime.
pub fn listen(request: Request) -> std::io::Result<UnboundedReceiver<()>> {
    imp::listen(request)
}

#[cfg(unix)]
mod imp {
    use super::Request;
    use tokio::signal::unix::{SignalKind, signal};
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    fn number(request: Request) -> libc::c_int {
        match request {
            Request::Stop => libc::SIGTERM,
            Request::Manual => libc::SIGUSR1,
        }
    }

    pub(super) fn send(pid: u32, request: Request) -> std::io::Result<()> {
        let pid = libc::pid_t::try_from(pid)
            .map_err(|_| std::io::Error::other("the process id is out of range"))?;
        // SAFETY: the signal asks the server to do one of the things it handles.
        if unsafe { libc::kill(pid, number(request)) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    pub(super) fn listen(request: Request) -> std::io::Result<UnboundedReceiver<()>> {
        let kind = match request {
            Request::Stop => SignalKind::terminate(),
            Request::Manual => SignalKind::user_defined1(),
        };
        let mut signals = signal(kind)?;
        let (sender, receiver) = unbounded_channel();
        tokio::spawn(async move {
            while signals.recv().await.is_some() {
                if sender.send(()).is_err() {
                    return;
                }
            }
        });
        Ok(receiver)
    }
}

#[cfg(windows)]
mod imp {
    use super::Request;
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, INFINITE, OpenEventW, SetEvent, WaitForSingleObject,
    };

    /// The access `OpenEventW` asks for to set an event.
    const EVENT_MODIFY_STATE: u32 = 0x0002;
    /// What `WaitForSingleObject` returns when the event was set.
    const WAIT_OBJECT_0: u32 = 0;

    /// `Local\<id>-<request>-<pid>` as a null-terminated UTF-16 string.
    fn name(pid: u32, request: Request) -> Vec<u16> {
        let what = match request {
            Request::Stop => "stop",
            Request::Manual => "manual",
        };
        format!("Local\\{}-{what}-{pid}", crate::brand::ID)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect()
    }

    pub(super) fn send(pid: u32, request: Request) -> std::io::Result<()> {
        let name = name(pid, request);
        // SAFETY: the name is null-terminated; a null handle is an error.
        let event = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
        if event.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: the handle is open; it is closed once below.
        let set = unsafe { SetEvent(event) };
        let error = std::io::Error::last_os_error();
        // SAFETY: as above.
        unsafe { CloseHandle(event) };
        if set == 0 { Err(error) } else { Ok(()) }
    }

    /// An event handle that the waiting thread owns for the rest of the process.
    struct Event(HANDLE);
    // SAFETY: an event handle may be waited on from any thread.
    unsafe impl Send for Event {}

    pub(super) fn listen(request: Request) -> std::io::Result<UnboundedReceiver<()>> {
        let name = name(std::process::id(), request);
        // An auto-reset event, not set: each SetEvent wakes the waiting thread once.
        // SAFETY: the name is null-terminated; a null handle is an error.
        let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let event = Event(handle);
        let (sender, receiver) = unbounded_channel();
        std::thread::spawn(move || {
            let event = event;
            loop {
                // SAFETY: the handle stays open for as long as this thread waits on it.
                let woke = unsafe { WaitForSingleObject(event.0, INFINITE) };
                if woke != WAIT_OBJECT_0 || sender.send(()).is_err() {
                    break;
                }
            }
            // SAFETY: the handle was created above and is closed once.
            unsafe { CloseHandle(event.0) };
        });
        Ok(receiver)
    }
}
