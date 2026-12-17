//! A thread on the second CPU core (the "system core"), for the save writer.
//!
//! The game runs on core 0 and leaves core 1 idle. An application may borrow
//! part of core 1's time once it sets a limit (`APT_SetAppCpuTimeLimit`);
//! writing a save is mostly waiting on the SD card, so a small share does.
//! Rust's `std::thread` can't pick a core on this target, so the thread is
//! made with libctru's `threadCreate` directly.

use scene::write_behind::Join;
use std::ffi::c_void;

/// Share of core 1's time lent to this application, in percent. libctru
/// allows 5–89; homebrew commonly uses about 30 to leave the system room.
const CPU_TIME_LIMIT: u32 = 30;

/// Stack for the writer: std::fs and newlib, nothing deep.
const STACK: usize = 64 * 1024;

/// `CUR_THREAD_HANDLE` in libctru's svc.h.
const CURRENT_THREAD: u32 = 0xFFFF_8000;

/// A libctru thread handle, moved to whoever joins it.
struct Handle(ctru_sys::Thread);

// Safety: libctru allows joining and freeing a thread from any thread.
unsafe impl Send for Handle {}

/// Lends core 1 to the application. Returns whether threads may start there.
pub fn enable(apt: &mut ctru::services::apt::Apt) -> bool {
    apt.set_app_cpu_time_limit(CPU_TIME_LIMIT).is_ok()
}

/// Runs `job` on a new thread on core 1 if `on_core1`, else on a standard
/// thread (still worth it: a save write mostly waits on the card, and the
/// game keeps running meanwhile). `None` if no thread could start.
pub fn spawn(job: Box<dyn FnOnce() + Send>, on_core1: bool) -> Option<Join> {
    if on_core1 {
        match spawn_core1(job) {
            Ok(join) => return Some(join),
            Err(job) => return spawn_std(job),
        }
    }
    spawn_std(job)
}

fn spawn_std(job: Box<dyn FnOnce() + Send>) -> Option<Join> {
    let handle = std::thread::Builder::new()
        .name("save writer".into())
        .spawn(job)
        .ok()?;
    Some(Box::new(move || {
        let _ = handle.join();
    }))
}

extern "C" fn entry(arg: *mut c_void) {
    // Safety: `arg` is the box `spawn_core1` leaked for this thread alone.
    let job = unsafe { Box::from_raw(arg as *mut Box<dyn FnOnce() + Send>) };
    job();
}

/// Gives the job back if the thread couldn't be made.
fn spawn_core1(job: Box<dyn FnOnce() + Send>) -> Result<Join, Box<dyn FnOnce() + Send>> {
    // Just below the main thread's priority (a larger number is lower), so
    // the writer never holds up a frame where the two compete.
    let mut prio = 0x30;
    let _ = unsafe { ctru_sys::svcGetThreadPriority(&mut prio, CURRENT_THREAD) };
    let prio = (prio + 1).min(0x3F);
    let arg = Box::into_raw(Box::new(job));
    let thread =
        unsafe { ctru_sys::threadCreate(Some(entry), arg as *mut c_void, STACK, prio, 1, false) };
    if thread.is_null() {
        // Safety: the thread never started, so the box is still ours.
        return Err(*unsafe { Box::from_raw(arg) });
    }
    let handle = Handle(thread);
    Ok(Box::new(move || {
        let handle = handle;
        unsafe {
            let _ = ctru_sys::threadJoin(handle.0, u64::MAX);
            ctru_sys::threadFree(handle.0);
        }
    }))
}
