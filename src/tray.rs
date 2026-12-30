//! The icon by the clock: settings, HUD, quit. What is picked reaches the app as a command on page "app".

use crate::settings::Settings;

/// Opens the settings in a window of its own (Edge, which every Windows 10 and 11 has), else in the browser.
#[cfg(windows)]
pub fn open(url: &str) {
    use std::os::windows::process::CommandExt;
    let run = |args: &[&str]| std::process::Command::new("cmd").args(args).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success());
    if !run(&["/C", "start", "", "msedge", &format!("--app={url}")]) {
        run(&["/C", "start", "", url]);
    }
}

#[cfg(not(windows))]
pub fn start(_url: String, _settings: Settings) {}

#[cfg(windows)]
pub fn start(url: String, settings: Settings) {
    let _ = win::WHAT.set((url, settings));
    std::thread::spawn(|| {
        // SAFETY: the window and the icon are made, used and taken away on this thread only.
        unsafe { win::run() }
    });
}

#[cfg(windows)]
pub use win::remove;

#[cfg(windows)]
mod win {
    use super::{open, Settings};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub static WHAT: OnceLock<(String, Settings)> = OnceLock::new();
    static WINDOW: AtomicUsize = AtomicUsize::new(0);
    /// The taskbar says this when it starts again, and every icon has to be put back.
    static AGAIN: AtomicU32 = AtomicU32::new(0);
    const CLICK: u32 = WM_APP + 1;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// A cyan diamond, drawn here so that no icon file is needed.
    unsafe fn picture() -> HICON {
        let mut colour = [0u8; 32 * 32 * 4];
        for y in 0..32i32 {
            for x in 0..32i32 {
                let d = (x - 16).abs() + (y - 16).abs();
                if d <= 15 && (d >= 10 || d <= 4) {
                    colour[(y * 32 + x) as usize * 4..][..4].copy_from_slice(&[255, 214, 86, 255]);
                }
            }
        }
        CreateIcon(null_mut(), 32, 32, 1, 32, [0u8; 128].as_ptr(), colour.as_ptr())
    }

    unsafe fn data(window: HWND) -> NOTIFYICONDATAW {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = window;
        n.uID = 1;
        n
    }

    unsafe fn add(window: HWND) {
        let mut n = data(window);
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        n.uCallbackMessage = CLICK;
        n.hIcon = picture();
        for (to, from) in n.szTip.iter_mut().zip(wide("Star Citizen Edge (unofficial)")) {
            *to = from;
        }
        Shell_NotifyIconW(NIM_ADD, &n);
    }

    pub fn remove() {
        let window = WINDOW.load(SeqCst) as HWND;
        if !window.is_null() {
            // SAFETY: the icon is named by its window and number; a gone one is just not found.
            unsafe { Shell_NotifyIconW(NIM_DELETE, &data(window)) };
        }
    }

    pub unsafe fn run() {
        let class = wide("sc-edge-tray");
        let me = GetModuleHandleW(null());
        let wc = WNDCLASSW { lpfnWndProc: Some(on), hInstance: me, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        AGAIN.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), SeqCst);
        let window = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), me, null());
        if window.is_null() {
            return;
        }
        WINDOW.store(window as usize, SeqCst);
        add(window);
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }

    unsafe fn menu(window: HWND) {
        let Some((url, settings)) = WHAT.get() else { return };
        let m = CreatePopupMenu();
        for (id, label) in [(1, "Settings"), (2, "Hide or show the HUD"), (3, "Move the HUD boxes"), (4, "Quit")] {
            AppendMenuW(m, MF_STRING, id, wide(label).as_ptr());
        }
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // Without this the menu would not close by a click elsewhere.
        SetForegroundWindow(window);
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, 0, window, null());
        DestroyMenu(m);
        match picked {
            1 => open(url),
            2 => settings.push("app", "hud", None),
            3 => settings.push("app", "layout", None),
            4 => settings.push("app", "quit", None),
            _ => {}
        }
    }

    unsafe extern "system" fn on(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if message == CLICK {
            match l as u32 {
                WM_LBUTTONUP => {
                    if let Some((url, _)) = WHAT.get() {
                        open(url);
                    }
                }
                WM_RBUTTONUP => menu(window),
                _ => {}
            }
            return 0;
        }
        if message == AGAIN.load(SeqCst) && message != 0 {
            add(window);
            return 0;
        }
        DefWindowProcW(window, message, w, l)
    }
}
