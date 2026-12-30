//! Windows: the virtual gamepad (ViGEm), keys and mouse, hiding the real pad (HidHide).

use crate::map::{Down, Key, Out, Stroke, XPad};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// What the game last asked the virtual pad to rumble: heavy in the high byte, light in the low.
pub static GAME_RUMBLE: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// The Xbox pad the game sees.
pub struct Virtual {
    pad: vigem_client::Xbox360Wired<vigem_client::Client>,
    last: Option<XPad>,
}

impl Virtual {
    pub fn new() -> Result<Self, String> {
        let why = |e| format!("the virtual gamepad driver (ViGEmBus) does not answer: {e:?}");
        let client = vigem_client::Client::connect().map_err(why)?;
        let mut pad = vigem_client::Xbox360Wired::new(client, vigem_client::TargetId::XBOX360_WIRED);
        pad.plugin().map_err(why)?;
        pad.wait_ready().map_err(why)?;
        // The game's rumble reaches only this pad: it is noted, for the real one. Ends as the pad is unplugged.
        if let Ok(requests) = pad.request_notification() {
            let _ = requests.spawn_thread(|_, n| GAME_RUMBLE.store(u16::from_be_bytes([n.large_motor, n.small_motor]), std::sync::atomic::Ordering::Relaxed));
        }
        Ok(Virtual { pad, last: None })
    }

    pub fn send(&mut self, x: XPad) -> Result<(), String> {
        if self.last == Some(x) {
            return Ok(());
        }
        let [thumb_lx, thumb_ly, thumb_rx, thumb_ry] = x.sticks;
        let report = vigem_client::XGamepad {
            buttons: vigem_client::XButtons(x.buttons),
            left_trigger: x.l2,
            right_trigger: x.r2,
            thumb_lx,
            thumb_ly,
            thumb_rx,
            thumb_ry,
        };
        self.pad.update(&report).map_err(|e| format!("the virtual gamepad took no report: {e:?}"))?;
        self.last = Some(x);
        Ok(())
    }
}

/// Keys and mouse buttons now down by this app's doing.
#[derive(Default)]
pub struct Keyboard(Down);

fn send(input: INPUT) -> bool {
    // SAFETY: one input of the size given.
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1 }
}

fn key((code, extended): Key, down: bool) -> bool {
    let flags = KEYEVENTF_SCANCODE | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 } | if down { 0 } else { KEYEVENTF_KEYUP };
    send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: code, dwFlags: flags, time: 0, dwExtraInfo: 0 } } })
}

fn mouse(dx: i32, dy: i32, data: i32, flags: u32) -> bool {
    send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as _, dwFlags: flags, time: 0, dwExtraInfo: 0 } } })
}

impl Keyboard {
    /// Whether `out` presses, clicks or scrolls anything new.
    pub fn adds(&self, out: &Out) -> bool {
        self.0.adds(out)
    }

    /// Presses and lets go until the keys down are those of `out`. False if Windows refused one.
    pub fn send(&mut self, out: &Out) -> bool {
        self.0.follow(out, |s| match s {
            Stroke::Key(k, down) => key(k, down),
            Stroke::Mouse(bit, down) => mouse(0, 0, 0, match (bit, down) {
                (1, true) => MOUSEEVENTF_LEFTDOWN,
                (1, false) => MOUSEEVENTF_LEFTUP,
                (2, true) => MOUSEEVENTF_RIGHTDOWN,
                (2, false) => MOUSEEVENTF_RIGHTUP,
                (_, true) => MOUSEEVENTF_MIDDLEDOWN,
                (_, false) => MOUSEEVENTF_MIDDLEUP,
            }),
            Stroke::Move(x, y) => mouse(x, y, 0, MOUSEEVENTF_MOVE),
            Stroke::Wheel(w) => mouse(0, 0, w * 120, MOUSEEVENTF_WHEEL),
        })
    }

    pub fn release(&mut self) {
        self.send(&Out::default());
    }
}

/// The full image name of a process, as Windows paths or as the drivers know it.
fn image(process: HANDLE, native: bool) -> Option<String> {
    let mut name = [0u16; 1024];
    let mut len = name.len() as u32;
    // SAFETY: the buffer is as long as told.
    let ok = unsafe { QueryFullProcessImageNameW(process, u32::from(native), name.as_mut_ptr(), &mut len) };
    (ok != 0).then(|| String::from_utf16_lossy(&name[..len as usize]))
}

/// False when another SC Edge runs already. The name is held until the program ends.
pub fn only_one() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name = wide("Local\\SCEdgeRunning");
    // SAFETY: a null-ended name that outlives the call. A handle to another copy's name is given back at once, so
    // that the name ends with that copy.
    unsafe {
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        let taken = !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS;
        if taken {
            CloseHandle(handle);
        }
        !taken
    }
}

/// Are all of these keys down now, whatever window is in front?
pub fn keys_down(keys: &[u16]) -> bool {
    // SAFETY: a plain question to Windows.
    !keys.is_empty() && keys.iter().all(|&k| unsafe { GetAsyncKeyState(i32::from(k)) } < 0)
}

/// Is Star Citizen's window the one in front?
pub fn game_in_front() -> bool {
    // SAFETY: plain questions to Windows, with buffers as long as told.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return false;
        }
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if !process.is_null() {
            let name = image(process, false);
            CloseHandle(process);
            if let Some(name) = name {
                return name.to_ascii_lowercase().ends_with("\\starcitizen.exe");
            }
        }
        let mut title = [0u16; 128];
        let n = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&title[..n]).trim() == "Star Citizen"
    }
}

const fn code(function: u32) -> u32 {
    (32769 << 16) | (1 << 14) | (function << 2)
}
const GET_WHITELIST: u32 = code(2048);
const SET_WHITELIST: u32 = code(2049);
const GET_BLACKLIST: u32 = code(2050);
const SET_BLACKLIST: u32 = code(2051);
const GET_ACTIVE: u32 = code(2052);
const SET_ACTIVE: u32 = code(2053);
const GET_INVERSE: u32 = code(2054);
const ADD_SESSION: u32 = code(2056);

/// HidHide, while this app runs: the pad is hidden only as long as the program lives.
pub struct Hider {
    device: HANDLE,
    was_on: bool,
    hidden: bool,
    /// An older HidHide: the pad went into its lasting list, noted here until it is taken out again.
    lasting: Vec<String>,
    note: PathBuf,
    /// The pad was still hidden by the copy that started this one, all the way until now.
    pub kept: bool,
    /// The next copy sees to it.
    over: bool,
}

impl Hider {
    fn call(&self, code: u32, input: &[u8], output: &mut [u8]) -> Option<usize> {
        let mut got = 0;
        // SAFETY: the buffers are as long as told.
        let ok = unsafe {
            DeviceIoControl(
                self.device,
                code,
                if input.is_empty() { null() } else { input.as_ptr().cast() },
                input.len() as u32,
                if output.is_empty() { null_mut() } else { output.as_mut_ptr().cast() },
                output.len() as u32,
                &mut got,
                null_mut(),
            )
        };
        (ok != 0).then_some(got as usize)
    }

    fn switch(&self, code: u32) -> Option<bool> {
        let mut b = [0u8];
        self.call(code, &[], &mut b).map(|_| b[0] != 0)
    }

    fn list(&self, code: u32) -> Option<Vec<String>> {
        // As HidHide's own program asks: first how long, then with room for just that.
        let need = self.call(code, &[], &mut [])?;
        let mut raw = vec![0u8; need];
        let n = self.call(code, &[], &mut raw)?.min(need);
        let text: Vec<u16> = raw[..n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(text.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect())
    }

    fn multi(list: &[String]) -> Vec<u8> {
        let mut text: Vec<u16> = list.iter().flat_map(|s| wide(s)).collect();
        text.push(0);
        if list.is_empty() {
            text.push(0);
        }
        text.iter().flat_map(|c| c.to_le_bytes()).collect()
    }

    fn open() -> Result<Self, String> {
        let name = wide(r"\\.\HidHide");
        // SAFETY: a plain open of the driver's own device.
        let device = unsafe { CreateFileW(name.as_ptr(), 0x8000_0000, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut()) };
        if device == INVALID_HANDLE_VALUE {
            return Err(format!("HidHide does not answer ({}). Close its settings window if it is open", std::io::Error::last_os_error()));
        }
        Ok(Hider { device, was_on: false, hidden: false, lasting: Vec::new(), note: PathBuf::new(), kept: false, over: false })
    }

    fn error(what: &str) -> String {
        format!("{what} ({})", std::io::Error::last_os_error())
    }

    /// Takes the noted pads out of HidHide's lasting list and puts its main switch back.
    fn take_out(&self, instances: &[String], note: &Path, was_on: bool) -> Result<(), String> {
        let mut list = self.list(GET_BLACKLIST).ok_or_else(|| Self::error("HidHide did not give its device list"))?;
        list.retain(|d| !instances.iter().any(|i| d.eq_ignore_ascii_case(i)));
        self.call(SET_BLACKLIST, &Self::multi(&list), &mut []).ok_or_else(|| Self::error("HidHide did not take the pad out of its list"))?;
        if !was_on {
            self.call(SET_ACTIVE, &[0], &mut []);
        }
        let _ = std::fs::remove_file(note);
        Ok(())
    }

    /// The pads in the lasting list, and whether HidHide was on before.
    fn read(note: &Path) -> Option<(Vec<String>, bool)> {
        let text = std::fs::read_to_string(note).ok()?;
        let mut lines = text.lines();
        let (first, was) = (lines.next()?, lines.next()?);
        Some((std::iter::once(first).chain(lines).filter(|l| !l.is_empty()).map(str::to_owned).collect(), was == "on"))
    }

    fn write(&self) -> Result<(), String> {
        let was = if self.was_on { "on" } else { "off" };
        let more: String = self.lasting.iter().skip(1).map(|i| format!("{i}\n")).collect();
        let first = self.lasting.first().map_or("", String::as_str);
        std::fs::write(&self.note, format!("{first}\n{was}\n{more}")).map_err(|e| format!("{} cannot be written: {e}", self.note.display()))
    }

    /// Undoes what a run that ended without tidying up left behind. True if there was something.
    pub fn restore(note: &Path) -> Result<bool, String> {
        let Some((all, was_on)) = Self::read(note) else { return Ok(false) };
        Self::open()?.take_out(&all, note, was_on)?;
        Ok(true)
    }

    /// Lets this program through, then hides the pads at `instances` from everything else.
    pub fn hide(instances: &[String], note: &Path) -> Result<Self, String> {
        let mut h = Self::open()?;
        h.note = note.to_owned();
        if h.switch(GET_INVERSE).ok_or_else(|| Self::error("HidHide did not say how its list works"))? {
            return Err("HidHide's application list is inverted; the app leaves it alone".into());
        }
        // SAFETY: a handle of this program itself.
        let own = image(unsafe { GetCurrentProcess() }, true).ok_or("this program's own path is not known")?;
        let mut allowed = h.list(GET_WHITELIST).ok_or_else(|| Self::error("HidHide did not give its application list"))?;
        if !allowed.iter().any(|a| a.eq_ignore_ascii_case(&own)) {
            allowed.push(own);
            h.call(SET_WHITELIST, &Self::multi(&allowed), &mut []).ok_or_else(|| Self::error("HidHide did not take this program into its list"))?;
        }
        let on = h.switch(GET_ACTIVE).ok_or_else(|| Self::error("HidHide did not say whether it is on"))?;
        h.was_on = on;
        // Handed over by the copy before: what it put into the lasting list is ours now, and so is what was before it.
        if let Some((lasting, was_on)) = Self::read(note) {
            (h.lasting, h.was_on, h.kept) = (lasting, was_on, on);
        }
        let session = h.also(instances)?;
        h.hidden = true;
        if !on {
            h.call(SET_ACTIVE, &[1], &mut []).ok_or_else(|| Self::error("HidHide could not be switched on"))?;
        }
        // Hidden for this run from here on, so the lasting list is not needed any more. HidHide itself stays on.
        if session {
            let lasting = std::mem::take(&mut h.lasting);
            if note.exists() {
                h.take_out(&lasting, note, true)?;
            }
        }
        Ok(h)
    }

    /// For a restart: the pads stay hidden after this copy has ended, until the next one takes over. A game that runs
    /// would else take the real pad in the moment between the two.
    pub fn hand_over(&mut self, instances: &[String]) -> Result<(), String> {
        self.last(instances)?;
        self.write()?;
        self.over = true;
        Ok(())
    }

    /// Hides more of them. True where they are hidden for just as long as this program lives, which newer versions can.
    pub fn also(&mut self, instances: &[String]) -> Result<bool, String> {
        if self.call(ADD_SESSION, &Self::multi(instances), &mut []).is_some() {
            return Ok(true);
        }
        self.last(instances).map(|()| false)
    }

    /// Hides them for good, until they are taken out again.
    fn last(&mut self, instances: &[String]) -> Result<(), String> {
        let mut list = self.list(GET_BLACKLIST).ok_or_else(|| Self::error("HidHide did not give its device list"))?;
        // One already there was put there by you; it stays.
        let new: Vec<String> = instances.iter().filter(|i| !list.iter().any(|d| d.eq_ignore_ascii_case(i))).cloned().collect();
        if new.is_empty() {
            return Ok(());
        }
        list.extend(new.iter().cloned());
        self.lasting.extend(new);
        // Noted first, so that it can be undone even after a crash.
        self.write()?;
        self.call(SET_BLACKLIST, &Self::multi(&list), &mut []).ok_or_else(|| Self::error("HidHide did not take the pad into its list"))?;
        Ok(())
    }
}

impl Drop for Hider {
    fn drop(&mut self) {
        if self.over {
        } else if !self.lasting.is_empty() {
            let _ = self.take_out(&self.lasting, &self.note, self.was_on);
        } else if self.hidden && !self.was_on {
            // A pad hidden for this run comes back by itself; the main switch is put back here.
            self.call(SET_ACTIVE, &[0], &mut []);
        }
        // SAFETY: opened above, closed once.
        unsafe { CloseHandle(self.device) };
    }
}

/// The keys and mouse buttons down now, by Windows' numbers.
pub fn all_down() -> Vec<u16> {
    // 16 to 18 are Shift, Ctrl and Alt of either side; the sided ones say more.
    // SAFETY: a plain question to Windows.
    (1..255u16).filter(|k| !(16..=18).contains(k) && unsafe { GetAsyncKeyState(i32::from(*k)) } < 0).collect()
}

fn scan_name(code: u32, extended: bool) -> Option<String> {
    let mut name = [0u16; 64];
    let at = ((code << 16) | (u32::from(extended) << 24)) as i32;
    // SAFETY: the buffer is as long as told.
    let n = unsafe { GetKeyNameTextW(at, name.as_mut_ptr(), name.len() as i32) };
    (n > 0).then(|| String::from_utf16_lossy(&name[..n as usize]))
}

/// The name of a key as the app sends it.
pub fn key_name((code, extended): Key) -> String {
    scan_name(u32::from(code), extended).unwrap_or_else(|| format!("#{code}"))
}

/// The name of a key or mouse button by Windows' number.
pub fn virtual_name(key: u16) -> String {
    match key {
        1 => "Mouse left".into(),
        2 => "Mouse right".into(),
        4 => "Mouse middle".into(),
        5 => "Mouse 4".into(),
        6 => "Mouse 5".into(),
        _ => {
            // SAFETY: a plain question to Windows.
            let code = unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_VSC_EX) };
            scan_name(code & 0xFF, code & 0xFF00 != 0).unwrap_or_else(|| format!("#{key}"))
        }
    }
}

/// The main screen at one moment. Blue comes first, and the fourth byte says nothing.
pub struct Still {
    pub w: u32,
    pub h: u32,
    bgrx: Vec<u8>,
}

impl Still {
    pub fn take() -> Self {
        use windows_sys::Win32::Graphics::Gdi::*;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        // SAFETY: each handle is made, used and let go here; the buffer is as large as the picture.
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let screen = GetDC(null_mut());
            let memory = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(memory, bitmap);
            BitBlt(memory, 0, 0, w, h, screen, 0, 0, SRCCOPY);
            SelectObject(memory, old);
            let mut info = Self::info(w, h);
            let mut bgrx = vec![0u8; w as usize * h as usize * 4];
            GetDIBits(memory, bitmap, 0, h as u32, bgrx.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
            DeleteObject(bitmap);
            DeleteDC(memory);
            ReleaseDC(null_mut(), screen);
            Still { w: w as u32, h: h as u32, bgrx }
        }
    }

    fn info(w: i32, h: i32) -> windows_sys::Win32::Graphics::Gdi::BITMAPINFO {
        use windows_sys::Win32::Graphics::Gdi::*;
        // SAFETY: plain data, all zero is a fine start.
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..unsafe { std::mem::zeroed() } };
        info
    }

    /// Draws it onto a window.
    pub fn paint(&self, onto: windows_sys::Win32::Graphics::Gdi::HDC) {
        use windows_sys::Win32::Graphics::Gdi::*;
        let (w, h) = (self.w as i32, self.h as i32);
        let info = Self::info(w, h);
        // SAFETY: the buffer is as large as told.
        unsafe { StretchDIBits(onto, 0, 0, w, h, 0, 0, w, h, self.bgrx.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY) };
    }

    /// For the AI helper.
    pub fn shot(&self) -> crate::helper::Shot {
        let rgb = self.bgrx.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        crate::helper::Shot { w: self.w, h: self.h, rgb }
    }

    /// Saved as a PNG in the background.
    pub fn save(&self, path: PathBuf) {
        let (w, h, mut rgb) = (self.w, self.h, Vec::with_capacity(self.bgrx.len() / 4 * 3));
        for p in self.bgrx.chunks_exact(4) {
            rgb.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        std::thread::spawn(move || {
            let Ok(file) = std::fs::File::create(path) else { return };
            let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            png.set_color(png::ColorType::Rgb);
            png.set_depth(png::BitDepth::Eight);
            png.set_compression(png::Compression::Fast);
            if let Ok(mut out) = png.write_header() {
                let _ = out.write_image_data(&rgb);
            }
        });
    }
}

/// The main screen as it looks now, saved as a PNG.
pub fn screenshot(path: PathBuf) {
    Still::take().save(path);
}
