//! A second way to the pad, without hidapi: one thread only reads and another only writes, so that a report the
//! radio takes its time with never holds up your presses. It can also take the pad for this app alone: Windows then
//! turns every other program away, whether HidHide lets it through or not.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::Arc;
use std::time::Duration;

use windows_sys::Win32::Devices::HumanInterfaceDevice::{HidD_FreePreparsedData, HidD_GetFeature, HidD_GetPreparsedData, HidD_SetNumInputBuffers, HidP_GetCaps, HIDP_CAPS, HIDP_STATUS_SUCCESS};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_IO_PENDING, ERROR_SHARING_VIOLATION, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::Threading::{CreateEventW, GetCurrentThread, SetThreadPriority, WaitForSingleObject, THREAD_PRIORITY_HIGHEST};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

/// Reports Windows keeps for us, and ones on their way out, at most. A pad that takes none loses the oldest feel, not a press.
const KEEP: u32 = 512;
const OUT: usize = 12;

/// A Windows handle, closed with its last owner.
struct Handle(HANDLE);
// SAFETY: a handle is only a number; Windows allows its use from any thread.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: ours, and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

pub struct Own {
    device: Arc<Handle>,
    ended: Arc<AtomicBool>,
    from: Receiver<Vec<u8>>,
    to: SyncSender<Vec<u8>>,
    pub alone: bool,
}

/// Why it could not be opened.
pub enum No {
    /// Another program has it open.
    Taken,
    Other(String),
}

impl Own {
    /// `path` as Windows lists it. With `alone` no other program can open it as long as this lives.
    pub fn open(path: &str, alone: bool) -> Result<Self, No> {
        let name: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let share = if alone { 0 } else { FILE_SHARE_READ | FILE_SHARE_WRITE };
        // SAFETY: a null-ended name; the handle is checked and owned from here on.
        let device = unsafe {
            let h = CreateFileW(name.as_ptr(), GENERIC_READ | GENERIC_WRITE, share, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_OVERLAPPED, std::ptr::null_mut());
            if h == INVALID_HANDLE_VALUE {
                let error = GetLastError();
                return Err(if error == ERROR_SHARING_VIOLATION { No::Taken } else { No::Other(format!("error {error}")) });
            }
            Arc::new(Handle(h))
        };
        let caps = caps(&device).ok_or_else(|| No::Other("it does not say how long its reports are".into()))?;
        // SAFETY: a handle of ours, and a buffer as long as told.
        unsafe {
            HidD_SetNumInputBuffers(device.0, KEEP);
            // Asking for this makes the pad send its full reports over Bluetooth.
            let mut b = vec![0u8; usize::from(caps.FeatureReportByteLength).max(64)];
            b[0] = 0x05;
            HidD_GetFeature(device.0, b.as_mut_ptr().cast(), b.len() as u32);
        }
        let ended = Arc::new(AtomicBool::new(false));
        let (say, from) = std::sync::mpsc::channel();
        let (to, told) = std::sync::mpsc::sync_channel::<Vec<u8>>(OUT);
        {
            let (device, ended) = (device.clone(), ended.clone());
            std::thread::spawn(move || {
                // SAFETY: this thread's own standing.
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                let Some(mut turn) = Turn::new() else { return ended.store(true, SeqCst) };
                let mut b = vec![0u8; usize::from(caps.InputReportByteLength)];
                while !ended.load(SeqCst) {
                    match turn.read(&device, &mut b, &ended) {
                        Some(n) if n > 0 && say.send(b[..n].to_vec()).is_ok() => {}
                        Some(0) => {}
                        _ => break,
                    }
                }
                ended.store(true, SeqCst);
            });
        }
        {
            let (device, ended) = (device.clone(), ended.clone());
            std::thread::spawn(move || {
                let Some(mut turn) = Turn::new() else { return };
                // Windows wants every report as long as the longest.
                let long = usize::from(caps.OutputReportByteLength);
                while let Ok(mut r) = told.recv() {
                    if ended.load(SeqCst) {
                        break;
                    }
                    r.resize(long.max(r.len()), 0);
                    turn.write(&device, &r);
                }
            });
        }
        Ok(Own { device, ended, from, to, alone })
    }

    /// The next report, waited for so long at most. `None` if there is none yet.
    pub fn read(&self, wait: Duration) -> Result<Option<Vec<u8>>, String> {
        match self.from.recv_timeout(wait) {
            Ok(r) => Ok(Some(r)),
            Err(RecvTimeoutError::Timeout) if !self.ended.load(SeqCst) => Ok(None),
            Err(_) => Err("it was disconnected".into()),
        }
    }

    /// Never waits. A report there is no room for is left out: the next one says all of it again.
    pub fn write(&self, r: &[u8]) {
        let _ = self.to.try_send(r.to_vec());
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        // What is still to be said, such as letting go of the motors, gets a moment.
        let to = std::mem::replace(&mut self.to, std::sync::mpsc::sync_channel(1).0);
        drop(to);
        std::thread::sleep(Duration::from_millis(60));
        self.ended.store(true, SeqCst);
        // SAFETY: ends the read that is waiting; its thread still owns the buffer and sees the end.
        unsafe { CancelIoEx(self.device.0, std::ptr::null()) };
    }
}

fn caps(device: &Handle) -> Option<HIDP_CAPS> {
    // SAFETY: Windows makes the data and frees it again; the struct is plain.
    unsafe {
        let mut data = 0;
        if HidD_GetPreparsedData(device.0, &mut data) == 0 {
            return None;
        }
        let mut caps: HIDP_CAPS = std::mem::zeroed();
        let ok = HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS;
        HidD_FreePreparsedData(data);
        ok.then_some(caps)
    }
}

/// One reading or writing at a time, and the event that tells when it is done.
struct Turn {
    done: Handle,
    over: Box<OVERLAPPED>,
}

impl Turn {
    fn new() -> Option<Self> {
        // SAFETY: a nameless event, reset by hand; a zeroed OVERLAPPED is a fresh one.
        unsafe {
            let done = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            (!done.is_null()).then(|| Turn { done: Handle(done), over: Box::new(std::mem::zeroed()) })
        }
    }

    fn fresh(&mut self) -> *mut OVERLAPPED {
        // SAFETY: plain data, and nothing of an earlier turn is under way: each is waited for.
        *self.over = unsafe { std::mem::zeroed() };
        self.over.hEvent = self.done.0;
        &mut *self.over
    }

    /// How many bytes came; `None` when the pad is gone.
    fn read(&mut self, device: &Handle, b: &mut [u8], ended: &AtomicBool) -> Option<usize> {
        let over = self.fresh();
        // SAFETY: buffer and OVERLAPPED outlive the reading: it is waited for, or cancelled and then waited for.
        unsafe {
            if ReadFile(device.0, b.as_mut_ptr(), b.len() as u32, std::ptr::null_mut(), over) == 0 && GetLastError() != ERROR_IO_PENDING {
                return None;
            }
            while WaitForSingleObject(self.done.0, 200) != WAIT_OBJECT_0 {
                if ended.load(SeqCst) {
                    CancelIoEx(device.0, over);
                    break;
                }
            }
            let mut n = 0;
            (GetOverlappedResult(device.0, over, &mut n, 1) != 0).then_some(n as usize)
        }
    }

    fn write(&mut self, device: &Handle, r: &[u8]) {
        let over = self.fresh();
        // SAFETY: as with reading; one the pad does not take within a second is given up.
        unsafe {
            if WriteFile(device.0, r.as_ptr(), r.len() as u32, std::ptr::null_mut(), over) == 0 && GetLastError() != ERROR_IO_PENDING {
                return;
            }
            if WaitForSingleObject(self.done.0, 1000) != WAIT_OBJECT_0 {
                CancelIoEx(device.0, over);
            }
            let mut n = 0;
            GetOverlappedResult(device.0, over, &mut n, 1);
        }
    }
}
