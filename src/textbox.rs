//! A box to type a note into, over a still of the screen as it was when asked. It takes the keyboard
//! for as long as it is open, so nothing typed reaches the game. Enter saves, Esc throws away.

use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, SetFocus, KEYEVENTF_KEYUP, VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT, GetKeyState};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::win::Still;

thread_local! {
    static STILL: std::cell::RefCell<Option<Still>> = const { std::cell::RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Shows the box and waits. `None` if thrown away, or if it lost the keyboard to another window.
pub fn ask(still: Still, title: &str) -> Option<String> {
    let title = wide(title);
    let (w, h) = (still.w as i32, still.h as i32);
    STILL.with(|s| *s.borrow_mut() = Some(still));
    // SAFETY: every window here is made, used and destroyed on this thread.
    unsafe {
        let game = GetForegroundWindow();
        let me = GetModuleHandleW(null());
        let class = wide("sc-edge-note");
        let wc = WNDCLASSW { lpfnWndProc: Some(on), hInstance: me, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        let window = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class.as_ptr(), title.as_ptr(), WS_POPUP | WS_VISIBLE, 0, 0, w, h, null_mut(), null_mut(), me, null());
        if window.is_null() {
            return None;
        }
        let (bw, bh) = ((w * 6 / 10).max(600), 150);
        let (bx, by) = ((w - bw) / 2, h - bh - h / 6);
        let label = CreateWindowExW(0, wide("STATIC").as_ptr(), title.as_ptr(), WS_CHILD | WS_VISIBLE, bx, by - 30, bw, 30, window, null_mut(), me, null());
        let edit = CreateWindowExW(0, wide("EDIT").as_ptr(), null(), WS_CHILD | WS_VISIBLE | WS_BORDER | (ES_MULTILINE | ES_AUTOVSCROLL) as u32, bx, by, bw, bh, window, null_mut(), me, null());
        let font = CreateFontW(26, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
        for control in [label, edit] {
            SendMessageW(control, WM_SETFONT, font as usize, 1);
        }
        take_front(window, game);
        SetFocus(edit);
        let mut text = None;
        let mut m: MSG = std::mem::zeroed();
        let had = std::time::Instant::now();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == WM_KEYDOWN && m.wParam == VK_ESCAPE as usize {
                break;
            }
            // Shift + Enter is a new line.
            if m.message == WM_KEYDOWN && m.wParam == VK_RETURN as usize && GetKeyState(VK_SHIFT as i32) >= 0 {
                let mut buffer = vec![0u16; 4000];
                let n = GetWindowTextW(edit, buffer.as_mut_ptr(), buffer.len() as i32).max(0) as usize;
                text = Some(String::from_utf16_lossy(&buffer[..n]).trim().to_owned()).filter(|s| !s.is_empty());
                break;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
            // Clicked away, or never got the keyboard: the box does not stay over the screen.
            if had.elapsed().as_secs() >= 2 && GetForegroundWindow() != window {
                break;
            }
        }
        DestroyWindow(window);
        DeleteObject(font);
        if !game.is_null() {
            SetForegroundWindow(game);
        }
        STILL.with(|s| *s.borrow_mut() = None);
        text
    }
}

/// Windows lets a program in the background come to the front only in roundabout ways.
unsafe fn take_front(window: HWND, front: HWND) {
    let theirs = GetWindowThreadProcessId(front, null_mut());
    let ours = GetCurrentThreadId();
    AttachThreadInput(ours, theirs, 1);
    // A touch of Alt counts as input of ours.
    keybd_event(VK_MENU as u8, 0, 0, 0);
    SetForegroundWindow(window);
    keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
    BringWindowToTop(window);
    AttachThreadInput(ours, theirs, 0);
    SetTimer(window, 1, 500, None);
}

unsafe extern "system" fn on(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_PAINT {
        let mut p: PAINTSTRUCT = std::mem::zeroed();
        let screen = BeginPaint(window, &mut p);
        STILL.with(|s| {
            if let Some(still) = s.borrow().as_ref() {
                still.paint(screen);
            }
        });
        EndPaint(window, &p);
        return 0;
    }
    DefWindowProcW(window, message, w, l)
}
