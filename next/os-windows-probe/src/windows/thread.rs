//! A thread with a message loop that shows the guard it is alive.

use std::ptr::null_mut;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_APP, WM_QUIT,
};

use super::guard::Watched;

pub struct Looping {
    id: u32,
    thread: JoinHandle<()>,
    watched: &'static Watched,
}

impl Looping {
    /// If the thread hangs, the guard ends the program meanwhile.
    pub fn end(self) {
        // SAFETY: only posts a message; a thread that is gone gives an error.
        unsafe { PostThreadMessageW(self.id, WM_QUIT, 0, 0) };
        let _ = self.thread.join();
        self.watched.gone();
    }
}

/// Runs `body` on a new thread. It must tell the given function when it is
/// ready, then call [`messages`], then clean up.
pub fn looping(
    watched: &'static Watched,
    body: impl FnOnce(&dyn Fn(Result<(), String>)) + Send + 'static,
) -> Result<Looping, String> {
    const NO_THREAD: &str = "Windowsが測定の準備を許しませんでした。何も変わっていません。";
    let (ready, is_ready) = channel();
    let thread = std::thread::Builder::new()
        .spawn(move || {
            // SAFETY: plain calls about this thread; peeking makes its queue,
            // so that `WM_QUIT` cannot come too early.
            let id = unsafe {
                let mut message: MSG = std::mem::zeroed();
                PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
                SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
                GetCurrentThreadId()
            };
            body(&|started: Result<(), String>| {
                let _ = ready.send(started.map(|()| id));
            });
        })
        .map_err(|_| NO_THREAD.to_owned())?;
    let id = is_ready.recv().map_err(|_| NO_THREAD.to_owned())??;
    watched.alive();
    watched.ask(id);
    Ok(Looping {
        id,
        thread,
        watched,
    })
}

/// Handles messages until `WM_QUIT` and answers the guard.
pub fn messages(watched: &Watched, mut f: impl FnMut(&MSG)) {
    // SAFETY: a plain message loop of this thread.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if message.hwnd.is_null() && message.message == WM_APP {
                watched.alive();
            } else {
                f(&message);
            }
        }
    }
}
