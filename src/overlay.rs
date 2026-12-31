//! The small boxes over the game: each a window of its own that lets every click through.
//! They put nothing into the game, so the game has to run in a window or borderless.
//! While the layout is being edited they take the mouse instead: drag to move, the wheel to resize.

use std::collections::BTreeMap;

pub use crate::draw::Shown;
use crate::extras::stage as extra;

/// The boxes, each of which comes and goes by itself.
pub const STRIP: usize = 0;
pub const CHAT: usize = 1;
pub const PRESSES: usize = 2;
pub const ALERT: usize = 3;
pub const KEYBOARD: usize = 4;
/// The HUD's other parts, when it is taken apart: one for each hand, and what is left over.
pub const LEFT: usize = 5;
pub const RIGHT: usize = 6;
/// What comes up above the strip, and moves.
pub const POPUPS: usize = 7;
pub const MORE: usize = 8;
/// What your craft is doing: shields and tanks, the height, and the call to pull up.
pub const CRAFT: usize = 9;
pub const HEIGHT: usize = 10;
pub const CALL: usize = 11;
/// The cards and instruments of the page "Ideas", in the order of extras/stage.rs from here on.
pub const EXTRAS: usize = 12;
pub const CARDS: usize = EXTRAS + extra::CARDS;
pub const TITLE: usize = EXTRAS + extra::NAME;
pub const ARCS: usize = EXTRAS + extra::ARCS;
pub const SIDE: usize = EXTRAS + extra::SIDE;
pub const LAMPS: usize = EXTRAS + extra::LAMPS;
pub const SCALES: usize = EXTRAS + extra::SCALES;
pub const AIM: usize = EXTRAS + extra::AIM;
pub const TAPE: usize = EXTRAS + extra::TAPE;
/// Over the whole screen, under everything else.
pub const MIST: usize = EXTRAS + extra::MIST;
pub const SLOTS: usize = EXTRAS + extra::BOXES;
pub const NAMES: [&str; SLOTS] = [
    "buttons", "chat", "presses", "alerts", "keyboard", "left", "right", "popups", "more", "craft", "height", "call",
    "cards", "title", "arcs", "gadgets", "lamps", "scales", "aim", "tape", "mist",
];
/// The boxes that lean with the HUD as you turn.
pub const LEANS: [usize; 11] = [STRIP, LEFT, RIGHT, POPUPS, MORE, CRAFT, HEIGHT, CARDS, SIDE, LAMPS, TAPE];
/// The HUD's own, in the order of `draw::PARTS`.
pub const HUD: [usize; 4] = [STRIP, LEFT, RIGHT, MORE];

/// Where a box was put: the middle of it and the edge it stays on as it grows, as shares of the screen's width and
/// height, so that it holds on another screen; and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub middle: f32,
    pub edge: f32,
    pub zoom: f32,
}

/// How a design stands on the screen until you move it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stand {
    /// One piece at the bottom.
    #[default]
    Whole,
    /// Each hand on its side, above what the game itself shows there.
    Apart,
    /// The two sides at the very edges.
    Rails,
    /// The two hands next to each other at the bottom.
    Line,
}

/// Every box's place: the HUD's are kept for each design, the others' are the same for all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    spots: BTreeMap<String, Spot>,
    /// The design that is up, as its places are named, and how it stands.
    look: String,
    pub stand: Stand,
    /// The craft you are in, while each has an arrangement of its own.
    craft: String,
}

/// The boxes that are not about your craft: they stand where they stand in all of them.
const EVERYWHERE: [usize; 5] = [CHAT, PRESSES, ALERT, KEYBOARD, MIST];

impl Layout {
    /// The design that is up now, and the class of your craft if that has places of its own.
    pub fn show(&mut self, design: &str, stand: Stand, craft: &str) {
        self.stand = stand;
        if self.craft != craft {
            self.craft = craft.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        }
        let apart = !matches!(stand, Stand::Whole | Stand::Rails);
        let name = if apart { format!("{design}-apart") } else { design.to_owned() };
        if self.look != name {
            self.look = name;
        }
    }

    /// What a box's place is called: in this craft, if it has its own.
    fn name(&self, slot: usize) -> String {
        if self.craft.is_empty() || EVERYWHERE.contains(&slot) {
            return self.usual(slot);
        }
        let look = if HUD.contains(&slot) { self.look.as_str() } else { "" };
        format!("{look}@{}.{}", self.craft, NAMES[slot])
    }

    fn usual(&self, slot: usize) -> String {
        if HUD.contains(&slot) && !self.look.is_empty() { format!("{}.{}", self.look, NAMES[slot]) } else { NAMES[slot].to_owned() }
    }

    fn own(&self, slot: usize) -> Option<Spot> {
        self.spots.get(&self.name(slot)).or_else(|| self.spots.get(&self.usual(slot))).copied()
    }

    /// Where a box was put, if it was.
    pub fn spot(&self, slot: usize) -> Option<Spot> {
        self.own(slot).or_else(|| {
            // From before each design had a place of its own: the HUD stood here, whichever it was.
            let old = self.spots.get(NAMES[STRIP]).filter(|_| slot == STRIP)?;
            Some(match self.stand {
                Stand::Whole => *old,
                Stand::Rails => Spot { middle: 0.5, zoom: 1.0, ..*old },
                Stand::Apart | Stand::Line => Spot { zoom: 1.0, ..*old },
            })
        })
    }

    /// The size of all parts together, beside each one's own.
    fn all(&self) -> f32 {
        if self.stand == Stand::Whole {
            return self.spot(STRIP).map_or(1.0, |s| s.zoom);
        }
        let craft = self.spots.get(&format!("{}@{}.all", self.look, self.craft)).filter(|_| !self.craft.is_empty());
        craft.or_else(|| self.spots.get(&format!("{}.all", self.look))).or_else(|| self.spots.get(NAMES[STRIP])).map_or(1.0, |s| s.zoom)
    }

    /// How large a box is shown beside its picture.
    pub fn zoom(&self, slot: usize) -> f32 {
        let own = self.spot(slot).map_or(1.0, |s| s.zoom);
        match slot {
            STRIP if self.stand == Stand::Whole => own,
            // What comes up above the HUD grows with it, and by itself on top of that.
            _ if HUD.contains(&slot) || [POPUPS, CRAFT, HEIGHT].contains(&slot) => own * self.all(),
            _ => own,
        }
    }

    /// Puts a box somewhere: its middle and its edge in pixels.
    pub fn put(&mut self, slot: usize, (middle, edge): (i32, i32), (sw, sh): (i32, i32)) {
        let (middle, edge) = (middle as f32 / sw.max(1) as f32, edge as f32 / sh.max(1) as f32);
        // Close to the middle of the screen it goes right there.
        let middle = if (middle - 0.5).abs() < 0.006 { 0.5 } else { middle.clamp(0.0, 1.0) };
        let zoom = self.spot(slot).map_or(1.0, |s| s.zoom);
        self.spots.insert(self.name(slot), Spot { middle, edge: edge.clamp(0.02, 1.0), zoom });
    }

    /// Makes one box larger or smaller, standing where it stands now.
    pub fn resize(&mut self, slot: usize, by: f32, at: (i32, i32), screen: (i32, i32)) {
        self.put(slot, at, screen);
        if let Some(s) = self.spots.get_mut(&self.name(slot)) {
            s.zoom = (s.zoom + by).clamp(0.5, 2.0);
        }
    }

    /// The same for the whole HUD, in as many parts as it is.
    pub fn resize_all(&mut self, by: f32, at: (i32, i32), screen: (i32, i32)) {
        if self.stand == Stand::Whole {
            return self.resize(STRIP, by, at, screen);
        }
        let zoom = (self.all() + by).clamp(0.5, 2.0);
        let name = if self.craft.is_empty() { format!("{}.all", self.look) } else { format!("{}@{}.all", self.look, self.craft) };
        self.spots.insert(name, Spot { middle: 0.0, edge: 0.0, zoom });
    }

    /// Reads a saved layout: a line a box, "name middle edge zoom". Older ones have places in pixels of this screen.
    pub fn read(text: &str, (sw, sh): (i32, i32)) -> Layout {
        let mut all = Layout::default();
        for line in text.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            let [name, middle, edge, zoom] = p[..] else { continue };
            let (Ok(x), Ok(y), Ok(zoom)) = (middle.parse::<f32>(), edge.parse::<f32>(), zoom.parse::<f32>()) else { continue };
            let pixels = !middle.contains('.') && !edge.contains('.');
            let (x, y) = if pixels { (x / sw.max(1) as f32, y / sh.max(1) as f32) } else { (x, y) };
            let known = |n: &str| NAMES.contains(&n);
            if !x.is_finite() || !y.is_finite() || !zoom.is_finite() || !(known(name) || name.split_once('.').is_some_and(|(_, part)| known(part) || part == "all")) {
                continue;
            }
            // Only the rails had sides then.
            let name = if pixels && ["left", "right"].contains(&name) { format!("rails.{name}") } else { name.to_owned() };
            all.spots.insert(name, Spot { middle: x.clamp(0.0, 1.0), edge: y.clamp(0.0, 1.0), zoom: zoom.clamp(0.5, 2.0) });
        }
        all
    }

    pub fn write(&self) -> String {
        self.spots.iter().map(|(n, s)| format!("{n} {:.4} {:.4} {:.2}\n", s.middle, s.edge, s.zoom)).collect()
    }
}

/// Left, top, right, bottom.
pub type Edges = [i32; 4];

/// So near, a box that you move goes the rest by itself.
const REACH: i32 = 14;
/// What is left between two boxes side by side.
const GAP: i32 = 8;

/// How much further a box should go to line up with the screen or with another box: edge to edge, middle to middle,
/// or right beside it.
pub fn snap(own: Edges, others: &[Edges], (sw, sh): (i32, i32)) -> (i32, i32) {
    let near = |to: &mut Option<i32>, by: i32| {
        if by.abs() <= REACH && to.is_none_or(|b| by.abs() < b.abs()) {
            *to = Some(by);
        }
    };
    let along = |low: usize, high: usize, size: i32| {
        let (a, b) = (own[low], own[high]);
        let mut best = None;
        for by in [12 - a, size - 12 - b, size / 2 - (a + b) / 2] {
            near(&mut best, by);
        }
        // The other direction decides whether a box is a neighbour at all.
        let (across_low, across_high) = (1 - low, 5 - high);
        for o in others {
            for by in [o[low] - a, o[high] - b, (o[low] + o[high]) / 2 - (a + b) / 2] {
                near(&mut best, by);
            }
            if own[across_low] < o[across_high] + REACH && own[across_high] > o[across_low] - REACH {
                near(&mut best, o[high] + GAP - a);
                near(&mut best, o[low] - GAP - b);
            }
        }
        best.unwrap_or(0)
    };
    (along(0, 2, sw), along(1, 3, sh))
}

/// The chat, the alerts and the cards hang from their top edge, the others stand on their bottom one.
pub fn hangs(slot: usize) -> bool {
    matches!(slot, CHAT | ALERT | CARDS | LAMPS)
}

/// How much of the bottom of the screen the strip takes, `top` being where it begins: wherever you put it, the
/// boxes that sit on it stay clear. With the strip in the upper part they have the bottom to themselves.
pub fn taken(top: i32, sh: i32) -> i32 {
    if top < sh / 3 { 0 } else { sh - 12 - top }
}

/// Where a box goes until you move it: its middle and the edge it stays on. `size` is the picture's as shown,
/// `strip` how much of the bottom the strip takes now, for the boxes that sit on it.
pub fn unmoved(slot: usize, corner: &str, stand: Stand, (sw, sh): (i32, i32), (w, h): (i32, i32), strip: i32) -> (i32, i32) {
    // On a very wide screen the sides stop where you would have to turn your head.
    let margin = (sw - sw.min(sh * 2)) / 2;
    // The hands stand a little in from the edges; the rails are drawn to stand right at them.
    let side = margin + w / 2 + if stand == Stand::Apart { sh / 13 } else { 0 };
    match (slot, stand) {
        (LEFT, Stand::Line) => return (sw / 2 - w / 2, sh - 12),
        (RIGHT, Stand::Line) => return (sw / 2 + w / 2, sh - 12),
        // On top of the two hands' bars.
        (STRIP, Stand::Line) => return (sw / 2, sh - 12 - h),
        // Right above what the game itself shows down there: its status on the left, the gun's keys on the right.
        (LEFT, _) => return (side, sh * 875 / 1000),
        (RIGHT, _) => return (sw - side, sh * 755 / 1000),
        // On both sides of what you fly at, on top of the strip; the call well above the middle.
        // On top of a HUD in one piece they leave its middle to what comes up there; between two hands they are nearer.
        (CRAFT, Stand::Whole) => return (sw / 2 - sh * 37 / 100, sh - 28 - strip),
        (HEIGHT, Stand::Whole) => return (sw / 2 + sh * 37 / 100, sh - 28 - strip),
        (CRAFT, _) => return (sw / 2 - sh * 21 / 100, sh - 28 - strip),
        (HEIGHT, _) => return (sw / 2 + sh * 21 / 100, sh - 28 - strip),
        (CALL, _) => return (sw / 2, sh * 33 / 100),
        // Above the left hand, below the chat over the right one, and what belongs to the view in its middle.
        (CARDS, _) => return (margin + w / 2 + 14, sh * 9 / 100),
        (SIDE, _) => return (sw - margin - w / 2 - 14, sh * 46 / 100),
        (TITLE, _) => return (sw / 2, sh * 29 / 100),
        (ARCS, _) => return (sw / 2 + sh * 52 / 100, sh * 40 / 100 + h / 2),
        (LAMPS, _) => return (sw / 2, sh * 6 / 100),
        (SCALES | AIM, _) => return (sw / 2, sh / 2 + h / 2),
        (TAPE, _) => return (margin + w / 2 + 6, sh * 56 / 100 + h / 2),
        (MIST, _) => return (sw / 2, sh),
        _ => {}
    }
    match corner {
        "chat" => (sw - w / 2 - 12, 12),
        "alerts" => (sw / 2, 12),
        _ if slot == MORE => (sw / 2, sh - 16 - strip),
        c if c.starts_with("top") => (sw / 2, 12 + h),
        _ if slot == PRESSES => (sw / 2, sh - 20 - strip),
        // Well clear of the strip and the presses on it.
        _ if slot == KEYBOARD => (sw / 2, sh - 64 - strip),
        _ => (sw / 2, sh - 12),
    }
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
pub fn show(_design: &str, _stand: Stand, _craft: &str) {}

#[cfg(not(windows))]
pub fn start(_slot: usize, _corner: &str, _shown: Shown) {}
#[cfg(not(windows))]
pub fn keep_in(_file: std::path::PathBuf) {}
#[cfg(not(windows))]
pub fn edit(_on: bool) {}
#[cfg(not(windows))]
pub fn snaps(_on: bool) {}
#[cfg(not(windows))]
pub fn size() -> (usize, usize) {
    (1920, 1080)
}
#[cfg(not(windows))]
pub fn unseen(_on: bool) -> bool {
    false
}
#[cfg(not(windows))]
pub fn reset() {}
#[cfg(not(windows))]
pub fn lift(_by: i32) {}
#[cfg(not(windows))]
pub fn clear(_by: i32) {}
#[cfg(not(windows))]
pub fn lean(_x: i32, _y: i32, _moving: bool) {}
#[cfg(not(windows))]
pub fn nudge(_dx: i32, _dy: i32, _zoom: f32) {}

#[cfg(windows)]
pub use win::{across, clear, edit, keep_in, lean, lift, nudge, reset, show, size, snaps, unseen};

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
    use super::{hangs, unmoved, Layout, Shown, Stand, AIM, ARCS, CALL, CARDS, CRAFT, HEIGHT, HUD, LEANS, MIST, MORE, POPUPS, SIDE, SLOTS, STRIP, TITLE};
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::SeqCst};
    use std::sync::{Mutex, MutexGuard, OnceLock};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    static SHOWN: [OnceLock<(Shown, String)>; SLOTS] = [const { OnceLock::new() }; SLOTS];
    static EDIT: AtomicBool = AtomicBool::new(false);
    static SNAPS: AtomicBool = AtomicBool::new(false);
    static LAYOUT: Mutex<Option<Layout>> = Mutex::new(None);
    static FILE: OnceLock<PathBuf> = OnceLock::new();
    /// How much of the bottom the strip takes now, for the boxes that sit on it; and the part above it, while that
    /// is where it was put by itself.
    static STRIP_HIGH: AtomicI32 = AtomicI32::new(0);
    static MORE_HIGH: AtomicI32 = AtomicI32::new(0);
    /// The strip's middle and bottom on the screen, and how far above that bottom the popups' picture ends, in
    /// the strip's own pixels.
    static STRIP_AT: [AtomicI32; 2] = [AtomicI32::new(0), AtomicI32::new(0)];
    static LIFT: AtomicI32 = AtomicI32::new(0);
    /// How much of the strip's own picture is taken from below, where the live boxes stand on it.
    static CLEAR: AtomicI32 = AtomicI32::new(0);
    /// How far the HUD leans from its place now, and whether that changes: then its windows look more often.
    static LEAN: [AtomicI32; 2] = [AtomicI32::new(0), AtomicI32::new(0)];
    static LEANING: AtomicBool = AtomicBool::new(false);
    /// Left out of what is filmed off the screen.
    static UNSEEN: AtomicBool = AtomicBool::new(false);
    static REFUSED: AtomicBool = AtomicBool::new(false);

    /// What each window has on screen, kept in its own memory.
    #[derive(Default)]
    struct State {
        slot: usize,
        seen: u64,
        moving: bool,
        editing: bool,
        ticks: u32,
        unseen: bool,
        /// How often it looks now, in milliseconds, and the size of what was drawn last.
        every: u32,
        size: (i32, i32),
    }

    struct Held(MutexGuard<'static, Option<Layout>>);
    impl std::ops::Deref for Held {
        type Target = Layout;
        fn deref(&self) -> &Layout {
            self.0.as_ref().expect("made when locked")
        }
    }
    impl std::ops::DerefMut for Held {
        fn deref_mut(&mut self) -> &mut Layout {
            self.0.as_mut().expect("made when locked")
        }
    }

    fn layout() -> Held {
        let mut l = LAYOUT.lock().unwrap_or_else(|e| e.into_inner());
        l.get_or_insert_default();
        Held(l)
    }

    fn screen() -> (i32, i32) {
        // SAFETY: plain questions to Windows.
        unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
    }

    /// The screen's size in pixels.
    pub fn size() -> (usize, usize) {
        let (w, h) = screen();
        (w.max(1) as usize, h.max(1) as usize)
    }

    /// The file the layout is read from and saved to.
    pub fn keep_in(file: PathBuf) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            *layout() = Layout::read(&text, screen());
        }
        let _ = FILE.set(file);
    }

    fn save(l: &Layout) {
        let Some(file) = FILE.get() else { return };
        // Written beside and moved over, so that a cut-off write never leaves half a file.
        let new = file.with_extension("new");
        if std::fs::write(&new, l.write()).is_ok() {
            let _ = std::fs::rename(&new, file);
        }
    }

    /// Every box back where the app puts it.
    pub fn reset() {
        let mut l = layout();
        let (look, stand, craft) = (l.look.clone(), l.stand, l.craft.clone());
        *l = Layout { look, stand, craft, ..Layout::default() };
        if let Some(f) = FILE.get() {
            let _ = std::fs::remove_file(f);
        }
    }

    /// The design that is up now, whose places are used and changed.
    pub fn show(design: &str, stand: Stand, craft: &str) {
        layout().show(design, stand, craft);
    }

    /// Whether a box you move lines up with the others.
    pub fn snaps(on: bool) {
        SNAPS.store(on, SeqCst);
    }

    /// Moves the HUD, in as many parts as it is, or changes its size, without the mouse.
    pub fn nudge(dx: i32, dy: i32, zoom: f32) {
        let mut l = layout();
        // From where each is now, which is not the bottom for every box.
        let now: Vec<_> = HUD.into_iter().filter_map(|slot| place(&l, slot).map(|p| (slot, p))).collect();
        if zoom != 0.0 {
            let at = now.iter().find(|(slot, _)| *slot == STRIP).map_or((screen().0 / 2, screen().1 - 12), |n| (n.1.0, n.1.1));
            l.resize_all(zoom, at, screen());
        } else {
            for (slot, (x, y, ..)) in now {
                l.put(slot, (x + dx, y + dy), screen());
            }
        }
        save(&l);
    }

    pub fn across() -> Option<f32> {
        let (w, h) = screen();
        (w > 0 && h > 0).then(|| w.min(h * 2) as f32 / layout().zoom(STRIP))
    }

    /// Where the popups stand above the strip's bottom.
    pub fn lift(by: i32) {
        LIFT.store(by, SeqCst);
    }

    /// How high the HUD reaches below the live boxes, in the strip's own pixels.
    pub fn clear(by: i32) {
        CLEAR.store(by, SeqCst);
    }

    /// Moves the HUD from its place by so many pixels, for as long as you are thrown about.
    pub fn lean(x: i32, y: i32, moving: bool) {
        LEAN[0].store(x, SeqCst);
        LEAN[1].store(y, SeqCst);
        LEANING.store(moving, SeqCst);
    }

    /// Keeps the HUD out of clips; you still see it. True once when Windows would not have it.
    pub fn unseen(on: bool) -> bool {
        UNSEEN.store(on, SeqCst);
        REFUSED.swap(false, SeqCst)
    }

    pub fn edit(on: bool) {
        EDIT.store(on, SeqCst);
    }

    /// A box's middle, its edge and its size now, if there is anything in it.
    fn place(l: &Layout, slot: usize) -> Option<(i32, i32, i32, i32)> {
        let (_, w, h) = picture_size(slot)?;
        let (zoom, (sw, sh)) = (l.zoom(slot), screen());
        if slot == MIST {
            return Some((sw / 2, sh, sw, sh));
        }
        let (w, h) = ((w as f32 * zoom) as i32, (h as f32 * zoom) as i32);
        let (x, y) = l.spot(slot).map_or_else(|| home(l, slot, (w, h)), |s| ((s.middle * sw as f32).round() as i32, (s.edge * sh as f32).round() as i32));
        Some((x, y, w, h))
    }

    fn home(l: &Layout, slot: usize, size: (i32, i32)) -> (i32, i32) {
        let (sw, sh) = screen();
        let strip = STRIP_AT.each_ref().map(|v| v.load(SeqCst));
        let more = MORE_HIGH.load(SeqCst);
        if slot == POPUPS {
            let up = (LIFT.load(SeqCst) as f32 * l.zoom(STRIP)) as i32 + more;
            return match strip {
                [_, 0] => (sw / 2, sh - 12 - up),
                [middle, bottom] => (middle, bottom - up),
            };
        }
        let high = STRIP_HIGH.load(SeqCst);
        // It goes with the middle part, wherever that is: above it, or below one at the top of the screen.
        if slot == MORE && strip[1] != 0 && l.stand != Stand::Whole {
            return if strip[1] < sh / 3 { (strip[0], strip[1] + 4 + size.1) } else { (strip[0], sh - 16 - high) };
        }
        // The strip's picture has room at its top that is empty most of the time: they stand on what is in it.
        if [CRAFT, HEIGHT].contains(&slot) && l.stand == Stand::Whole && strip[1] > sh / 3 {
            let (x, _) = unmoved(slot, "", l.stand, (sw, sh), size, 0);
            return (x, strip[1] - (CLEAR.load(SeqCst) as f32 * l.zoom(STRIP)) as i32 - 10);
        }
        unmoved(slot, SHOWN[slot].get().map_or("", |s| s.1.as_str()), l.stand, (sw, sh), size, if slot == MORE { high } else { high + more })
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
        SetTimer(window, 1, usual(slot), None);
        let mut m = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }

    fn usual(slot: usize) -> u32 {
        match slot {
            POPUPS => 16,
            CRAFT | HEIGHT | CALL | CARDS | TITLE | ARCS | SIDE | AIM => 25,
            _ => 40,
        }
    }

    fn idle(slot: usize) -> u32 {
        match slot {
            STRIP | super::LEFT | super::RIGHT | MORE | POPUPS | CALL | AIM => 40,
            _ => 100,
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
        let unseen = UNSEEN.load(SeqCst);
        if unseen != st.unseen {
            st.unseen = unseen;
            if SetWindowDisplayAffinity(window, if unseen { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) == 0 {
                REFUSED.store(true, SeqCst);
            }
        }
        let editing = EDIT.load(SeqCst) && st.slot != MIST;
        if editing != st.editing {
            st.editing = editing;
            let ex = GetWindowLongPtrW(window, GWL_EXSTYLE);
            let through = WS_EX_TRANSPARENT as isize;
            SetWindowLongPtrW(window, GWL_EXSTYLE, if editing { ex & !through } else { ex | through });
        }
        if st.moving {
            return;
        }
        let leans = LEANS.contains(&st.slot) && !editing;
        let l = layout();
        let placed = picture_size(st.slot).and_then(|p| place(&l, st.slot).map(|at| (p.0, at)));
        let by_itself = l.spot(st.slot).is_none();
        drop(l);
        let every = match placed {
            Some(_) if leans && LEANING.load(SeqCst) => 16,
            Some(_) => usual(st.slot),
            // With nothing to show it is enough to look now and then.
            None => idle(st.slot),
        };
        if every != st.every {
            st.every = every;
            SetTimer(window, 1, every, None);
        }
        let Some((n, (middle, edge, w, h))) = placed else {
            ShowWindow(window, SW_HIDE);
            match st.slot {
                STRIP => {
                    STRIP_HIGH.store(0, SeqCst);
                    STRIP_AT[1].store(0, SeqCst);
                }
                MORE => MORE_HIGH.store(0, SeqCst),
                _ => {}
            }
            return;
        };
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = middle - w / 2;
        let y = if hangs(st.slot) { edge } else { edge - h };
        match st.slot {
            STRIP => {
                STRIP_HIGH.store(super::taken(y, sh), SeqCst);
                STRIP_AT[0].store(x + w / 2, SeqCst);
                STRIP_AT[1].store(y + h, SeqCst);
            }
            MORE => MORE_HIGH.store(if by_itself && y > sh / 3 { h + 4 } else { 0 }, SeqCst),
            _ => {}
        }
        let (x, y) = if leans { (x + LEAN[0].load(SeqCst), y + LEAN[1].load(SeqCst)) } else { (x, y) };
        let mut now: RECT = std::mem::zeroed();
        GetWindowRect(window, &mut now);
        let hidden = IsWindowVisible(window) == 0;
        let same = now.left == x && now.top == y && now.right - now.left == w && now.bottom - now.top == h && !hidden;
        // Raised only when something changes, and now and then: boxes that keep raising over each other flicker.
        st.ticks += 1;
        if !same || st.ticks % 50 == 0 {
            // What lies over the whole view stays under the others.
            SetWindowPos(window, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | if st.slot == MIST { SWP_NOZORDER } else { 0 });
        }
        // Only moved, it keeps what is on it.
        if st.seen != n || hidden || st.size != (w, h) {
            (st.seen, st.size) = (n, (w, h));
            draw(window, st.slot, w, h);
        }
    }

    /// Where the window is now: its middle, and the edge it stays on.
    unsafe fn stands(window: HWND, slot: usize) -> (i32, i32) {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(window, &mut r);
        (r.left + (r.right - r.left) / 2, if hangs(slot) { r.top } else { r.bottom })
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
            // On its way, the rectangle Windows is about to move it to may be put right.
            WM_MOVING if st.editing && SNAPS.load(SeqCst) => {
                if let Some(r) = (l as *mut RECT).as_mut() {
                    let own = [r.left, r.top, r.right, r.bottom];
                    let others: Vec<_> = {
                        let l = layout();
                        (0..SLOTS).filter(|s| *s != st.slot && *s != MIST).filter_map(|s| place(&l, s).map(|(x, edge, w, h)| {
                            let y = if hangs(s) { edge } else { edge - h };
                            [x - w / 2, y, x - w / 2 + w, y + h]
                        })).collect()
                    };
                    let (x, y) = super::snap(own, &others, screen());
                    (r.left, r.right, r.top, r.bottom) = (r.left + x, r.right + x, r.top + y, r.bottom + y);
                }
                1
            }
            WM_EXITSIZEMOVE => {
                let mut l = layout();
                l.put(st.slot, stands(window, st.slot), screen());
                save(&l);
                st.moving = false;
                0
            }
            WM_MOUSEWHEEL if st.editing => {
                let up = (w >> 16) as i16 > 0;
                let mut l = layout();
                l.resize(st.slot, if up { 0.05 } else { -0.05 }, stands(window, st.slot), screen());
                save(&l);
                0
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }

    /// Puts the picture on the window with its own see-through parts, so only the ground is see-through
    /// and the words stay solid.
    unsafe fn draw(window: HWND, slot: usize, w: i32, h: i32) {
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
    let scaled = |v: u8, a: u32| ((u32::from(v) * a + 127) / 255) as u8;
    let ready = |row: &[u8], to: &mut [u8]| {
        for (p, q) in row.chunks_exact(4).zip(to.chunks_exact_mut(4)) {
            let a = u32::from(p[3]);
            if a == 0 {
                q.fill(0);
            } else {
                q.copy_from_slice(&[scaled(p[2], a), scaled(p[1], a), scaled(p[0], a), p[3]]);
            }
        }
    };
    // Most of the time nothing is resized, and boxes that move are drawn thirty times a second.
    if (w, h) == (tw, th) {
        return ready(rgba, to);
    }
    let mut all = vec![0; w * h * 4];
    ready(rgba, &mut all);
    // Between which two pixels each one lies, and how far towards the second, in parts of 256.
    let along = |n: usize, of: usize| -> Vec<(usize, usize, u32)> {
        (0..of).map(|i| {
            let f = ((i as f32 + 0.5) * n as f32 / of as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            (f as usize, (f as usize + 1).min(n - 1), (f.fract() * 256.0) as u32)
        }).collect()
    };
    let columns = along(w, tw);
    for ((y0, y1, ky), row) in along(h, th).into_iter().zip(to.chunks_exact_mut(tw * 4)) {
        let (upper, lower) = (&all[y0 * w * 4..][..w * 4], &all[y1 * w * 4..][..w * 4]);
        for ((x0, x1, kx), q) in columns.iter().zip(row.chunks_exact_mut(4)) {
            let part = |row: &[u8], i: usize| u32::from(row[x0 * 4 + i]) * (256 - kx) + u32::from(row[x1 * 4 + i]) * kx;
            for (i, q) in q.iter_mut().enumerate() {
                *q = ((part(upper, i) * (256 - ky) + part(lower, i) * ky + 32_768) >> 16) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (i32, i32) = (3840, 2160);

    #[test]
    fn a_layout_is_saved_and_read_back() {
        let mut all = Layout::default();
        all.show("keys", Stand::Apart, "");
        all.put(RIGHT, (3300, 1600), SCREEN);
        all.resize(RIGHT, 0.2, (3300, 1600), SCREEN);
        all.put(CHAT, (3000, 40), SCREEN);
        let mut again = Layout::read(&all.write(), (1920, 1080));
        again.show("keys", Stand::Apart, "");
        let (a, b) = (all.spot(RIGHT).unwrap(), again.spot(RIGHT).unwrap());
        assert!((a.middle - b.middle).abs() < 0.001 && (a.edge - b.edge).abs() < 0.001 && (b.zoom - 1.2).abs() < 0.001, "{a:?} {b:?}");
        assert!(again.spot(CHAT).is_some() && again.spot(LEFT).is_none());
        for bad in ["nonsense\nchat 1 2", "chat 0.5 0.5 much", "hat 0.5 0.5 1.0", "keys.hat 0.5 0.5 1.0", "chat NaN. 0.5 1.0", ""] {
            assert_eq!(Layout::read(bad, SCREEN), Layout::default(), "{bad}");
        }
    }

    #[test]
    fn a_box_you_move_lines_up() {
        let other = [1000, 1800, 1400, 2000];
        let go = |own: Edges| snap(own, &[other], SCREEN);
        assert_eq!(go([1010, 1500, 1210, 1600]), (-10, 0), "left to left");
        assert_eq!(go([1412, 1805, 1612, 1905]), (-4, -5), "beside it, with a gap, and top to top");
        assert_eq!(go([1700, 1000, 2130, 1100]), (5, 0), "the middle of the screen");
        assert_eq!(go([20, 5, 120, 105]), (-8, 7), "the screen's edges");
        assert_eq!(go([600, 700, 650, 750]), (0, 0));
        assert_eq!(go([1412, 100, 1612, 200]), (0, 0), "far above it is no neighbour");
    }

    #[test]
    fn a_ship_can_have_its_own_places() {
        let mut l = Layout::default();
        l.show("keys", Stand::Apart, "");
        l.put(LEFT, (500, 1800), SCREEN);
        l.put(CARDS, (300, 200), SCREEN);
        l.show("keys", Stand::Apart, "DRAK_Cutter");
        assert_eq!(l.spot(LEFT).map(|s| s.middle), Some(500.0 / 3840.0), "until it has its own it stands as everywhere");
        l.put(LEFT, (900, 1800), SCREEN);
        l.put(CARDS, (600, 200), SCREEN);
        l.resize_all(0.3, (0, 0), SCREEN);
        let mut l = Layout::read(&l.write(), SCREEN);
        l.show("keys", Stand::Apart, "DRAK_Cutter");
        assert!((l.spot(LEFT).unwrap().middle - 900.0 / 3840.0).abs() < 0.001 && (l.spot(CARDS).unwrap().middle - 600.0 / 3840.0).abs() < 0.001 && (l.zoom(LEFT) - 1.3).abs() < 0.01);
        l.show("keys", Stand::Apart, "AEGS_Gladius");
        assert!((l.spot(LEFT).unwrap().middle - 500.0 / 3840.0).abs() < 0.001 && (l.spot(CARDS).unwrap().middle - 300.0 / 3840.0).abs() < 0.001 && (l.zoom(LEFT) - 1.0).abs() < 0.01);
    }

    #[test]
    fn a_layout_from_before_stays_as_it_looked() {
        // Pixels of the screen, one HUD for all designs, sides only for the rails.
        let mut l = Layout::read("buttons 1920 2000 1.30\nright 3330 1500 1.10\npopups 1920 1700 1.00\n", SCREEN);
        l.show("compact", Stand::Whole, "");
        assert_eq!((l.spot(STRIP).unwrap().middle, l.zoom(STRIP)), (0.5, 1.3));
        assert!((l.zoom(POPUPS) - 1.3).abs() < 0.001);
        l.show("rails", Stand::Rails, "");
        assert!((l.zoom(RIGHT) - 1.43).abs() < 0.001 && (l.zoom(LEFT) - 1.3).abs() < 0.001 && (l.zoom(STRIP) - 1.3).abs() < 0.001);
        assert!((l.spot(RIGHT).unwrap().edge * 2160.0 - 1500.0).abs() < 0.1);
        l.show("orbit", Stand::Apart, "");
        assert!(l.spot(RIGHT).is_none(), "another design's sides stand where the app puts them");
    }

    #[test]
    fn each_design_keeps_its_own_places() {
        let mut l = Layout::default();
        l.show("keys", Stand::Whole, "");
        l.put(STRIP, (1000, 2000), SCREEN);
        l.show("keys", Stand::Apart, "");
        assert!(l.spot(STRIP).is_none(), "in parts it is another arrangement");
        l.put(LEFT, (500, 1000), SCREEN);
        l.show("orbit", Stand::Apart, "");
        assert!(l.spot(LEFT).is_none());
        l.show("keys", Stand::Apart, "");
        assert!(l.spot(LEFT).is_some());
        l.put(PRESSES, (1925, 1000), SCREEN);
        l.show("compact", Stand::Whole, "");
        assert_eq!(l.spot(PRESSES).unwrap().middle, 0.5, "the other boxes are the same for all, and find the middle");
    }

    #[test]
    fn all_parts_grow_together_and_each_by_itself() {
        let mut l = Layout::default();
        l.show("cluster", Stand::Apart, "");
        l.resize(LEFT, 0.5, (500, 1000), SCREEN);
        l.resize_all(0.2, (0, 0), SCREEN);
        assert!((l.zoom(LEFT) - 1.8).abs() < 0.001 && (l.zoom(RIGHT) - 1.2).abs() < 0.001 && (l.zoom(POPUPS) - 1.2).abs() < 0.001);
        assert_eq!(l.zoom(CHAT), 1.0);
        for _ in 0..40 {
            l.resize_all(0.2, (0, 0), SCREEN);
        }
        assert_eq!(l.zoom(RIGHT), 2.0);
        l.show("core", Stand::Whole, "");
        l.resize_all(-0.1, (1920, 2148), SCREEN);
        assert!((l.zoom(STRIP) - 0.9).abs() < 0.001);
    }

    #[test]
    fn the_sides_stand_above_the_games_own_words() {
        // Seen on foot on a screen of 3840 by 2160: the gun's keys start at 1640 on the right, the status at 1900 on the left.
        let size = (1020, 290);
        for stand in [Stand::Rails, Stand::Apart] {
            let (left, right) = (unmoved(LEFT, "bottom", stand, SCREEN, size, 0), unmoved(RIGHT, "bottom", stand, SCREEN, size, 0));
            assert!((1870..1900).contains(&left.1) && (1610..1640).contains(&right.1), "{left:?} {right:?}");
            assert_eq!(left.0, 3840 - right.0);
            assert_eq!(left.0 == 510, stand == Stand::Rails, "only the rails stand right at the edge");
        }
        // A screen three times as wide as high: nothing to turn your head for.
        assert_eq!(unmoved(LEFT, "bottom", Stand::Rails, (6480, 2160), size, 0).0, 1080 + 510);
        // The line's two hands meet in the middle, as they do in one piece.
        assert_eq!((unmoved(LEFT, "bottom", Stand::Line, SCREEN, size, 0).0, unmoved(RIGHT, "bottom", Stand::Line, SCREEN, size, 0).0), (1410, 2430));
    }

    #[test]
    fn a_strip_at_the_top_is_moved_from_there() {
        let (screen, size) = ((1920, 1080), (1536, 150));
        let at = |slot, corner, strip| unmoved(slot, corner, Stand::Whole, screen, size, strip);
        assert_eq!(at(STRIP, "top", 0), (960, 162), "it stands on its bottom edge there too");
        assert_eq!(at(STRIP, "bottom", 0), (960, 1068));
        assert_eq!(at(PRESSES, "bottom", 150), (960, 910));
        assert_eq!(at(MORE, "bottom", 150), (960, 914));
        // The strip moved up by 100: what sits on it goes along. Moved to the top, it is out of the way.
        assert_eq!(at(PRESSES, "bottom", taken(1068 - 100 - 150, 1080)), (960, 810));
        assert_eq!(taken(12, 1080), 0);
    }
}
