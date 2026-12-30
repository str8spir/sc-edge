//! The icon by the clock: settings, HUD, quit. What is picked reaches the app as a command on page "app".
//! While the app only waits for the game, a smaller icon with fewer choices stands there.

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

/// What ended the wait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Woken {
    /// The game was started.
    Game,
    /// You opened the app.
    Hand,
    Quit,
}

#[cfg(not(windows))]
pub fn start(_url: String, _settings: Settings, _closing: fn()) {}

#[cfg(not(windows))]
pub fn wait() -> Woken {
    Woken::Hand
}

/// Brings up a copy that runs already. False if there is none that answers.
#[cfg(not(windows))]
pub fn wake() -> bool {
    false
}

#[cfg(windows)]
pub fn start(url: String, settings: Settings, closing: fn()) {
    let _ = win::WHAT.set((url, settings));
    let _ = win::CLOSING.set(closing);
    std::thread::spawn(|| {
        // SAFETY: the window and the icon are made, used and taken away on this thread only.
        unsafe { win::run() }
    });
}

#[cfg(windows)]
pub use win::{remove, wait, wake};

#[cfg(windows)]
mod win {
    use super::{open, Settings, Woken};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub static WHAT: OnceLock<(String, Settings)> = OnceLock::new();
    /// Lets go of the pad before Windows signs you out or shuts down.
    pub static CLOSING: OnceLock<fn()> = OnceLock::new();
    static WINDOW: AtomicUsize = AtomicUsize::new(0);
    /// The taskbar says this when it starts again, and every icon has to be put back.
    static AGAIN: AtomicU32 = AtomicU32::new(0);
    const CLICK: u32 = WM_APP + 1;
    const WAKE: u32 = WM_APP + 2;
    const RUNS: &str = "sc-edge-tray";
    const WAITS: &str = "sc-edge-waiting";
    /// 0 while waiting.
    static WOKEN: AtomicU32 = AtomicU32::new(0);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// A cyan diamond, drawn here so that no icon file is needed. Grey while the app only waits.
    unsafe fn picture(awake: bool) -> HICON {
        let mut colour = [0u8; 32 * 32 * 4];
        for y in 0..32i32 {
            for x in 0..32i32 {
                let d = (x - 16).abs() + (y - 16).abs();
                if d <= 15 && (d >= 10 || d <= 4) {
                    colour[(y * 32 + x) as usize * 4..][..4].copy_from_slice(if awake { &[255, 214, 86, 255] } else { &[190, 170, 150, 255] });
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

    unsafe fn add(window: HWND, awake: bool) {
        let mut n = data(window);
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        n.uCallbackMessage = CLICK;
        n.hIcon = picture(awake);
        for (to, from) in n.szTip.iter_mut().zip(wide(if awake { "SC Edge (unofficial)" } else { "SC Edge waits for Star Citizen" })) {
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

    /// A window nobody sees, for the icon's messages.
    unsafe fn hidden(class: &str, on: WNDPROC) -> HWND {
        let class = wide(class);
        let me = GetModuleHandleW(null());
        let wc = WNDCLASSW { lpfnWndProc: on, hInstance: me, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        AGAIN.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), SeqCst);
        CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), me, null())
    }

    pub unsafe fn run() {
        let window = hidden(RUNS, Some(on));
        if window.is_null() {
            return;
        }
        WINDOW.store(window as usize, SeqCst);
        add(window, true);
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }

    /// Stands by the clock until the game starts or you open the app. The controller is left alone meanwhile.
    pub fn wait() -> Woken {
        // SAFETY: the window, its timer and its icon are made, used and taken away on this thread only.
        unsafe {
            let window = hidden(WAITS, Some(waiting));
            if window.is_null() {
                return Woken::Hand;
            }
            add(window, false);
            SetTimer(window, 1, 1500, None);
            let mut m = std::mem::zeroed();
            while WOKEN.load(SeqCst) == 0 && GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&m);
            }
            Shell_NotifyIconW(NIM_DELETE, &data(window));
            DestroyWindow(window);
        }
        match WOKEN.load(SeqCst) {
            1 => Woken::Game,
            2 => Woken::Hand,
            _ => Woken::Quit,
        }
    }

    unsafe extern "system" fn waiting(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match message {
            WM_TIMER => {
                if crate::desk::programs().iter().any(|p| p.starts_with(crate::desk::GAME)) {
                    WOKEN.store(1, SeqCst);
                }
                return 0;
            }
            WAKE => WOKEN.store(2, SeqCst),
            CLICK if l as u32 == WM_LBUTTONUP => WOKEN.store(2, SeqCst),
            CLICK if l as u32 == WM_RBUTTONUP => match choose(window, &["Open SC Edge now", "Quit"]) {
                1 => WOKEN.store(2, SeqCst),
                2 => WOKEN.store(3, SeqCst),
                _ => {}
            },
            m if m != 0 && m == AGAIN.load(SeqCst) => add(window, false),
            _ => return DefWindowProcW(window, message, w, l),
        }
        0
    }

    /// Brings up a copy that runs already. False if there is none that answers.
    pub fn wake() -> bool {
        // SAFETY: a window is looked up by its class; a message to one just gone is lost, no more.
        unsafe {
            [WAITS, RUNS].iter().any(|class| {
                let window = FindWindowW(wide(class).as_ptr(), null());
                !window.is_null() && PostMessageW(window, WAKE, 0, 0) != 0
            })
        }
    }

    /// Which of these you pick, counted from 1; 0 for none.
    unsafe fn choose(window: HWND, words: &[&str]) -> i32 {
        let m = CreatePopupMenu();
        for (id, label) in words.iter().enumerate() {
            AppendMenuW(m, MF_STRING, id + 1, wide(label).as_ptr());
        }
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // Without this the menu would not close by a click elsewhere.
        SetForegroundWindow(window);
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, at.x, at.y, 0, window, null());
        DestroyMenu(m);
        picked
    }

    unsafe fn menu(window: HWND) {
        let Some((url, settings)) = WHAT.get() else { return };
        match choose(window, &["Settings", "Hide or show the HUD", "Move the HUD boxes", "Quit"]) {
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
        if message == WAKE {
            if let Some((url, _)) = WHAT.get() {
                open(url);
            }
            return 0;
        }
        if message == WM_ENDSESSION && w != 0 {
            if let Some(closing) = CLOSING.get() {
                closing();
            }
            return 0;
        }
        if message == AGAIN.load(SeqCst) && message != 0 {
            add(window, true);
            return 0;
        }
        DefWindowProcW(window, message, w, l)
    }
}
