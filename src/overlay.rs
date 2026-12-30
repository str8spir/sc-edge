//! The small boxes over the game: each a window of its own that lets every click through.
//! They put nothing into the game, so the game has to run in a window or borderless.
//! While the layout is being edited they take the mouse instead: drag to move, the wheel to resize.

pub use crate::draw::Shown;

/// The boxes, each of which comes and goes by itself.
pub const STRIP: usize = 0;
pub const CHAT: usize = 1;
pub const PRESSES: usize = 2;
pub const ALERT: usize = 3;
pub const KEYBOARD: usize = 4;
/// The two sides of the rails: at the screen's edges, each at a height of its own.
pub const LEFT: usize = 5;
pub const RIGHT: usize = 6;
/// What comes up above the strip, and moves.
pub const POPUPS: usize = 7;
pub const SLOTS: usize = 8;
pub const NAMES: [&str; SLOTS] = ["buttons", "chat", "presses", "alerts", "keyboard", "left", "right", "popups"];

/// Where a box was put: the middle of it, the edge it stays on as it grows, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub middle: i32,
    pub edge: i32,
    pub zoom: f32,
}

/// The chat and the alerts hang from their top edge, the others stand on their bottom one.
pub fn hangs(slot: usize) -> bool {
    slot == CHAT || slot == ALERT
}

/// How much of the bottom of the screen the strip takes, `top` being where it begins: wherever you put it, the
/// boxes that sit on it stay clear. With the strip in the upper part they have the bottom to themselves.
pub fn taken(top: i32, sh: i32) -> i32 {
    if top < sh / 3 { 0 } else { sh - 12 - top }
}

/// Where a box goes until you move it: its middle and the edge it stays on. `size` is the picture's as shown,
/// `strip` how much of the bottom the strip takes now, for the boxes that sit on it.
pub fn unmoved(slot: usize, corner: &str, (sw, sh): (i32, i32), (w, h): (i32, i32), strip: i32) -> (i32, i32) {
    match corner {
        "chat" => (sw - w / 2 - 12, 12),
        "alerts" => (sw / 2, 12),
        c if c.starts_with("top") => (sw / 2, 12 + h),
        // Right above what the game itself shows down there: its status on the left, the gun's keys on the right.
        _ if slot == LEFT => (w / 2, sh * 875 / 1000),
        _ if slot == RIGHT => (sw - w / 2, sh * 755 / 1000),
        _ if slot == PRESSES => (sw / 2, sh - 20 - strip),
        // Well clear of the strip and the presses on it.
        _ if slot == KEYBOARD => (sw / 2, sh - 64 - strip),
        _ => (sw / 2, sh - 12),
    }
}

/// Reads the saved layout: a line a box, "name middle edge zoom".
pub fn read(text: &str) -> [Option<Spot>; SLOTS] {
    let mut all = [None; SLOTS];
    for line in text.lines() {
        let mut p = line.split_whitespace();
        let Some(slot) = p.next().and_then(|n| NAMES.iter().position(|x| *x == n)) else { continue };
        let (Some(middle), Some(edge), Some(zoom)) = (p.next(), p.next(), p.next()) else { continue };
        if let (Ok(middle), Ok(edge), Ok(zoom)) = (middle.parse(), edge.parse(), zoom.parse::<f32>()) {
            all[slot] = Some(Spot { middle, edge, zoom: zoom.clamp(0.5, 2.0) });
        }
    }
    all
}

pub fn write(all: &[Option<Spot>; SLOTS]) -> String {
    let line = |(n, s): (&&str, &Option<Spot>)| s.map(|s| format!("{n} {} {} {:.2}\n", s.middle, s.edge, s.zoom));
    NAMES.iter().zip(all).filter_map(line).collect()
}

/// How much to enlarge a picture `width` wide on this screen: designed for 1920 across.
#[cfg(not(windows))]
pub fn scale(_width: f32) -> f32 {
    1.0
}

#[cfg(windows)]
pub fn scale(width: f32) -> f32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SetProcessDPIAware, SM_CXSCREEN, SM_CYSCREEN};
    // SAFETY: plain questions to Windows. Without the first, a scaled screen would blur the strip.
    let (w, h) = unsafe {
        SetProcessDPIAware();
        (GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32)
    };
    // By height, so that a wide screen does not stretch it; never wider than the screen.
    (h / 1080.0).max(0.7).min(w * 0.96 / width)
}

/// How wide a picture must be, in pixels before its own resizing, to go from one edge of the screen to the
/// other. On a very wide screen it stops where you would have to turn your head.
#[cfg(not(windows))]
pub fn across() -> Option<f32> {
    None
}
#[cfg(not(windows))]
pub fn fill(_on: bool) {}

#[cfg(not(windows))]
pub fn start(_slot: usize, _corner: &str, _shown: Shown) {}
#[cfg(not(windows))]
pub fn keep_in(_file: std::path::PathBuf) {}
#[cfg(not(windows))]
pub fn edit(_on: bool) {}
#[cfg(not(windows))]
pub fn reset() {}
#[cfg(not(windows))]
pub fn lift(_by: i32) {}
#[cfg(not(windows))]
pub fn nudge(_slot: usize, _dx: i32, _dy: i32, _zoom: f32) {}

#[cfg(windows)]
pub use win::{across, edit, fill, keep_in, lift, nudge, reset};

#[cfg(windows)]
pub fn start(slot: usize, corner: &str, shown: Shown) {
    let corner = corner.to_owned();
    std::thread::spawn(move || {
        // SAFETY: all of the window's calls are on this thread, with values that live as long.
        unsafe { win::run(slot, &corner, shown) }
    });
}

#[cfg(windows)]
mod win {
    use super::{hangs, read, unmoved, write, Shown, Spot, LEFT, POPUPS, RIGHT, SLOTS, STRIP};
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::SeqCst};
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    static SHOWN: [OnceLock<(Shown, String)>; SLOTS] = [const { OnceLock::new() }; SLOTS];
    static EDIT: AtomicBool = AtomicBool::new(false);
    static SPOTS: Mutex<[Option<Spot>; SLOTS]> = Mutex::new([None; SLOTS]);
    /// The strip's picture is as wide as the screen: only its height on the screen is yours to choose.
    static FILL: AtomicBool = AtomicBool::new(false);
    static FILE: OnceLock<PathBuf> = OnceLock::new();
    /// How much of the bottom the strip takes now, for the boxes that sit on it.
    static STRIP_HIGH: AtomicI32 = AtomicI32::new(0);
    /// The strip's middle and bottom on the screen, and how far above that bottom the popups' picture ends, in
    /// the strip's own pixels.
    static STRIP_AT: [AtomicI32; 2] = [AtomicI32::new(0), AtomicI32::new(0)];
    static LIFT: AtomicI32 = AtomicI32::new(0);

    /// What each window has on screen, kept in its own memory.
    #[derive(Default)]
    struct State {
        slot: usize,
        seen: u64,
        moving: bool,
        editing: bool,
        ticks: u32,
    }

    /// The file the layout is read from and saved to.
    pub fn keep_in(file: PathBuf) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            *SPOTS.lock().unwrap_or_else(|e| e.into_inner()) = read(&text);
        }
        let _ = FILE.set(file);
    }

    /// Every box back where the app puts it.
    pub fn reset() {
        *SPOTS.lock().unwrap_or_else(|e| e.into_inner()) = [None; SLOTS];
        if let Some(f) = FILE.get() {
            let _ = std::fs::remove_file(f);
        }
    }

    /// Moves a box, or changes its size, without the mouse.
    pub fn nudge(slot: usize, dx: i32, dy: i32, zoom: f32) {
        // SAFETY: plain questions to Windows.
        let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        // The rails' sides go up and down with their middle.
        if slot == STRIP && dy != 0 && FILL.load(SeqCst) {
            nudge(LEFT, 0, dy, 0.0);
            nudge(RIGHT, 0, dy, 0.0);
        }
        // From where it is now, which is not the bottom for every box.
        let s = spot(slot).unwrap_or_else(|| {
            let (middle, edge) = home(slot, (sw, sh), picture_size(slot).map_or((0, 0), |p| (p.1, p.2)));
            Spot { middle, edge, zoom: 1.0 }
        });
        keep(slot, Spot { middle: (s.middle + dx).clamp(0, sw), edge: (s.edge + dy).clamp(40, sh), zoom: (s.zoom + zoom).clamp(0.5, 2.0) });
    }

    pub fn across() -> Option<f32> {
        // SAFETY: plain questions to Windows.
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32) };
        (w > 0.0 && h > 0.0).then(|| w.min(h * 2.0) / spot(STRIP).map_or(1.0, |s| s.zoom))
    }

    pub fn fill(on: bool) {
        FILL.store(on, SeqCst);
    }

    /// Where the popups stand above the strip's bottom.
    pub fn lift(by: i32) {
        LIFT.store(by, SeqCst);
    }

    pub fn edit(on: bool) {
        EDIT.store(on, SeqCst);
    }

    fn home(slot: usize, screen: (i32, i32), size: (i32, i32)) -> (i32, i32) {
        if slot == POPUPS {
            let up = (LIFT.load(SeqCst) as f32 * spot(STRIP).map_or(1.0, |s| s.zoom)) as i32;
            return match STRIP_AT.each_ref().map(|v| v.load(SeqCst)) {
                [_, 0] => (screen.0 / 2, screen.1 - 12 - up),
                [middle, bottom] => (middle, bottom - up),
            };
        }
        unmoved(slot, SHOWN[slot].get().map_or("", |s| s.1.as_str()), screen, size, STRIP_HIGH.load(SeqCst))
    }

    fn spot(slot: usize) -> Option<Spot> {
        SPOTS.lock().unwrap_or_else(|e| e.into_inner())[slot]
    }

    fn keep(slot: usize, s: Spot) {
        let mut all = SPOTS.lock().unwrap_or_else(|e| e.into_inner());
        all[slot] = Some(s);
        if let Some(f) = FILE.get() {
            let _ = std::fs::write(f, write(&all));
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub unsafe fn run(slot: usize, corner: &str, shown: Shown) {
        let _ = SHOWN[slot].set((shown, corner.to_owned()));
        let class = wide("sc-edge-display");
        let me = GetModuleHandleW(null());
        let wc = WNDCLASSW { lpfnWndProc: Some(on), hInstance: me, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_SIZEALL), ..std::mem::zeroed() };
        // The second box finds it registered already, which does no harm.
        RegisterClassW(&wc);
        let style = WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let title = wide("Star Citizen Edge (unofficial)");
        let window = CreateWindowExW(style, class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), me, null());
        if window.is_null() {
            return;
        }
        let state = Box::into_raw(Box::new(State { slot, seen: u64::MAX, ..State::default() }));
        SetWindowLongPtrW(window, GWLP_USERDATA, state as isize);
        // Popups move: their window looks more often.
        SetTimer(window, 1, if slot == POPUPS { 16 } else { 40 }, None);
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }

    unsafe fn state<'a>(window: HWND) -> Option<&'a mut State> {
        (GetWindowLongPtrW(window, GWLP_USERDATA) as *mut State).as_mut()
    }

    fn picture_size(slot: usize) -> Option<(u64, i32, i32)> {
        let (shown, _) = SHOWN[slot].get()?;
        let s = shown.lock().unwrap_or_else(|e| e.into_inner());
        s.1.as_ref().map(|p| (s.0, p.w as i32, p.h as i32))
    }

    /// Moves and sizes the window to the newest picture, in its place.
    unsafe fn refresh(window: HWND, st: &mut State) {
        let editing = EDIT.load(SeqCst);
        if editing != st.editing {
            st.editing = editing;
            let ex = GetWindowLongPtrW(window, GWL_EXSTYLE);
            let through = WS_EX_TRANSPARENT as isize;
            SetWindowLongPtrW(window, GWL_EXSTYLE, if editing { ex & !through } else { ex | through });
        }
        if st.moving {
            return;
        }
        let Some((n, w, h)) = picture_size(st.slot) else {
            ShowWindow(window, SW_HIDE);
            if st.slot == STRIP {
                STRIP_HIGH.store(0, SeqCst);
            }
            return;
        };
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let saved = spot(st.slot);
        // The sides and the popups grow with the rest of the HUD, and by themselves on top of that.
        let side = [LEFT, RIGHT, POPUPS].contains(&st.slot);
        let zoom = saved.map_or(1.0, |s| s.zoom) * spot(STRIP).filter(|_| side).map_or(1.0, |s| s.zoom);
        let (w, h) = ((w as f32 * zoom) as i32, (h as f32 * zoom) as i32);
        let (middle, edge) = saved.map_or_else(|| home(st.slot, (sw, sh), (w, h)), |s| (s.middle, s.edge));
        // On a very wide screen they stop where you would have to turn your head.
        let margin = (sw - sw.min(sh * 2)) / 2;
        let x = match st.slot {
            STRIP if FILL.load(SeqCst) => (sw - w) / 2,
            LEFT => margin,
            RIGHT => sw - margin - w,
            _ => middle - w / 2,
        };
        let y = if hangs(st.slot) { edge } else { edge - h };
        if st.slot == STRIP {
            STRIP_HIGH.store(super::taken(y, sh), SeqCst);
            STRIP_AT[0].store(x + w / 2, SeqCst);
            STRIP_AT[1].store(y + h, SeqCst);
        }
        let mut now: RECT = std::mem::zeroed();
        GetWindowRect(window, &mut now);
        let same = now.left == x && now.top == y && now.right - now.left == w && now.bottom - now.top == h && IsWindowVisible(window) != 0;
        // Raised only when something changes, and now and then: boxes that keep raising over each other flicker.
        st.ticks += 1;
        if !same || st.ticks % 50 == 0 {
            SetWindowPos(window, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        if st.seen != n || !same {
            st.seen = n;
            show(window, st.slot, w, h);
        }
    }

    /// Where the window is now becomes where it stays.
    unsafe fn put(window: HWND, slot: usize, zoom: f32) {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(window, &mut r);
        // A picture from edge to edge has no place of its own across: the other designs' one stays.
        let across = slot == STRIP && FILL.load(SeqCst);
        let middle = spot(slot).filter(|_| across).map_or(r.left + (r.right - r.left) / 2, |s| s.middle);
        keep(slot, Spot { middle, edge: if hangs(slot) { r.top } else { r.bottom }, zoom });
    }

    unsafe extern "system" fn on(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        let Some(st) = state(window) else { return DefWindowProcW(window, message, w, l) };
        match message {
            WM_TIMER => {
                refresh(window, st);
                0
            }
            WM_ERASEBKGND => 1,
            // The whole box is its own title bar while the layout is being edited.
            WM_NCHITTEST if st.editing => HTCAPTION as LRESULT,
            WM_ENTERSIZEMOVE => {
                st.moving = true;
                0
            }
            WM_EXITSIZEMOVE => {
                put(window, st.slot, spot(st.slot).map_or(1.0, |s| s.zoom));
                st.moving = false;
                0
            }
            WM_MOUSEWHEEL if st.editing => {
                let up = (w >> 16) as i16 > 0;
                let zoom = (spot(st.slot).map_or(1.0, |s| s.zoom) + if up { 0.1 } else { -0.1 }).clamp(0.5, 2.0);
                put(window, st.slot, zoom);
                0
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }

    /// Puts the picture on the window with its own see-through parts, so only the ground is see-through
    /// and the words stay solid.
    unsafe fn show(window: HWND, slot: usize, w: i32, h: i32) {
        let Some(pic) = SHOWN[slot].get().and_then(|(s, _)| s.lock().unwrap_or_else(|e| e.into_inner()).1.clone()) else { return };
        if w <= 0 || h <= 0 || pic.w == 0 || pic.h == 0 {
            return;
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        // A negative height for rows from the top.
        info.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let mut bits: *mut core::ffi::c_void = null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bitmap.is_null() && !bits.is_null() {
            let to = std::slice::from_raw_parts_mut(bits.cast::<u8>(), w as usize * h as usize * 4);
            super::premultiplied(&pic.rgba, pic.w, pic.h, to, w as usize, h as usize);
            let old = SelectObject(memory, bitmap);
            let size = SIZE { cx: w, cy: h };
            let from = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(window, screen, null(), &size, memory, &from, 0, &blend, ULW_ALPHA);
            SelectObject(memory, old);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
    }
}

/// The picture resized into `to`, blue first and each colour already scaled by its alpha, as Windows wants.
#[cfg_attr(not(windows), allow(dead_code))]
fn premultiplied(rgba: &[u8], w: usize, h: usize, to: &mut [u8], tw: usize, th: usize) {
    let at = |x: usize, y: usize| {
        let p = &rgba[(y * w + x) * 4..][..4];
        let a = f32::from(p[3]);
        [f32::from(p[2]) * a / 255.0, f32::from(p[1]) * a / 255.0, f32::from(p[0]) * a / 255.0, a]
    };
    for y in 0..th {
        let fy = ((y as f32 + 0.5) * h as f32 / th as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (y0, ky) = (fy as usize, fy.fract());
        for x in 0..tw {
            let fx = ((x as f32 + 0.5) * w as f32 / tw as f32 - 0.5).clamp(0.0, (w - 1) as f32);
            let (x0, kx) = (fx as usize, fx.fract());
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
            for i in 0..4 {
                let top = a[i] + (b[i] - a[i]) * kx;
                let low = c[i] + (d[i] - c[i]) * kx;
                to[(y * tw + x) * 4 + i] = (top + (low - top) * ky + 0.5) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_is_saved_and_read_back() {
        let mut all = [None; SLOTS];
        all[RIGHT] = Some(Spot { middle: 1700, edge: 800, zoom: 1.0 });
        all[CHAT] = Some(Spot { middle: 1500, edge: 20, zoom: 1.3 });
        assert_eq!(read(&write(&all)), all);
        assert_eq!(read("nonsense\nchat 1 2"), [None; SLOTS]);
        assert_eq!(read("buttons 1920 2148 1.00\n")[STRIP], Some(Spot { middle: 1920, edge: 2148, zoom: 1.0 }), "a layout from before the sides");
    }

    #[test]
    fn the_sides_stand_above_the_games_own_words() {
        // Seen on foot on a screen of 3840 by 2160: the gun's keys start at 1640 on the right, the status at 1900 on the left.
        let (screen, size) = ((3840, 2160), (1020, 290));
        let (left, right) = (unmoved(LEFT, "bottom", screen, size, 0), unmoved(RIGHT, "bottom", screen, size, 0));
        assert!((1870..1900).contains(&left.1) && (1610..1640).contains(&right.1), "{left:?} {right:?}");
        assert_eq!((left.0, right.0), (510, 3330));
    }

    #[test]
    fn a_strip_at_the_top_is_moved_from_there() {
        let (screen, size) = ((1920, 1080), (1536, 150));
        assert_eq!(unmoved(STRIP, "top", screen, size, 0), (960, 162), "it stands on its bottom edge there too");
        assert_eq!(unmoved(STRIP, "bottom", screen, size, 0), (960, 1068));
        assert_eq!(unmoved(PRESSES, "bottom", screen, size, 150), (960, 910));
        // The strip moved up by 100: what sits on it goes along. Moved to the top, it is out of the way.
        assert_eq!(unmoved(PRESSES, "bottom", screen, size, taken(1068 - 100 - 150, 1080)), (960, 810));
        assert_eq!(taken(12, 1080), 0);
    }
}
