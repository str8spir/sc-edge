//! Draws the HUD strip into a picture, so the desktop window and the headset show the same thing.
//! The mode's name, up to two rows of pills saying what the buttons do, and the legend of the layers.

use crate::buttons::{self, NAMES};
use crate::hud::{Chip, Panel};
use fontdue::{Font, FontSettings};
use std::sync::Arc;

pub mod change;
mod compact;
mod dials;
mod line;
pub mod liquid;
pub mod live;
pub mod extras;
pub mod visor;
pub mod moves;
pub mod motion;
mod rails;
mod ring;
pub mod spoken;
pub mod things;

/// The HUD designs to choose from, by the name in the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Design {
    /// The first one, and the way back if another cannot show something.
    #[default]
    Strip,
    Compact,
    /// Two dials with the actions' pictures on them.
    Ring,
    /// The dials with the buttons themselves, or with round keys.
    Keys,
    Orbit,
    /// Round instruments with every button on an arc about them: one for both hands, or one for each.
    Core,
    Cluster,
    Rails,
    Line,
}

/// The only list of them: the settings page, the pad's menu and the tests are held to it.
pub const DESIGNS: [(&str, Design); 9] = [
    ("compact", Design::Compact), ("keys", Design::Keys), ("orbit", Design::Orbit), ("core", Design::Core), ("cluster", Design::Cluster),
    ("ring", Design::Ring), ("line", Design::Line), ("rails", Design::Rails), ("strip", Design::Strip),
];

/// The parts of a design. In one piece they share the first one's picture.
pub const PARTS: [&str; 4] = ["middle", "left", "right", "more"];
pub const MIDDLE: usize = 0;
pub const LEFT: usize = 1;
pub const RIGHT: usize = 2;
pub const MORE: usize = 3;
pub type Parts = [Option<Picture>; 4];

impl Design {
    pub fn named(name: &str) -> Design {
        DESIGNS.iter().find(|d| d.0 == name).map_or(Design::Compact, |d| d.1)
    }

    pub fn name(self) -> &'static str {
        DESIGNS.iter().find(|d| d.1 == self).map_or("compact", |d| d.0)
    }

    /// Whether its parts can stand by themselves.
    pub fn splits(self) -> bool {
        !matches!(self, Design::Core | Design::Strip)
    }

    /// Whether it has instruments for how you or your ship are.
    pub fn gauged(self) -> bool {
        matches!(self, Design::Compact | Design::Core | Design::Cluster)
    }
}

impl Detail {
    pub fn named(name: &str) -> Detail {
        match name {
            "quiet" => Detail::Quiet,
            "full" => Detail::Full,
            _ => Detail::Compact,
        }
    }
}
pub use compact::{maker, Detail, Maker};

/// Red, green, blue, alpha, row after row from the top.
#[derive(Clone, Default, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

/// The picture to show and its number; `None` hides it.
pub type Shown = std::sync::Arc<std::sync::Mutex<(u64, Option<Picture>)>>;

#[derive(Clone)]
pub struct Fonts {
    /// Inter: the words on the strip.
    bold: Arc<Font>,
    text: Arc<Font>,
    /// B612, made for cockpit screens: the buttons and titles.
    key: Arc<Font>,
    /// Bebas Neue: what they do, narrow enough to fit many.
    word: Arc<Font>,
    /// What you changed in the sc-user folder.
    pub look: crate::look::Look,
    /// Which HUD design, how much the compact one says, and the maker of the ship you sit in.
    pub design: Design,
    pub detail: Detail,
    pub maker: Option<Maker>,
}

/// The strip's width before scaling.
pub const WIDTH: f32 = 1600.0;

/// Every box's ground: nearly black, 35% see-through.
const DEEP: [u8; 4] = [0, 3, 8, 166];
const CYAN: [u8; 3] = [86, 214, 255];
const AMBER: [u8; 3] = [255, 178, 56];
const RED: [u8; 3] = [255, 82, 70];
const WHITE: [u8; 3] = [236, 248, 255];
const SOFT: [u8; 3] = [150, 190, 210];

impl Fonts {
    pub fn load() -> Result<Self, String> {
        let read = |b: &[u8]| Font::from_bytes(b, FontSettings::default()).map(Arc::new).map_err(|e| format!("a built-in font: {e}"));
        Ok(Fonts { key: read(include_bytes!("../fonts/B612-Bold.otf"))?, word: read(include_bytes!("../fonts/BebasNeue-Regular.otf"))?, bold: read(include_bytes!("../fonts/Inter-Bold.otf"))?, text: read(include_bytes!("../fonts/Inter-SemiBold.otf"))?, look: Default::default(), design: Design::Strip, detail: Detail::default(), maker: None })
    }
}

fn width(f: &Font, text: &str, size: f32) -> f32 {
    text.chars().map(|c| f.metrics(c, size).advance_width).sum()
}

struct Canvas {
    pic: Picture,
    /// Pixels to a unit of the design.
    s: f32,
    /// Where in the whole design this picture starts, in pixels.
    from: (i32, i32),
}

/// What a design draws on: one picture for all, or one for each part, which then can stand anywhere.
struct Sheets {
    all: Vec<Canvas>,
    split: bool,
}

impl Sheets {
    /// `size` is that of the whole design, `parts` where in it each part is: left, top, width, height.
    fn new(size: (f32, f32), parts: Option<[[f32; 4]; 4]>, s: f32) -> Sheets {
        let of = |[x, y, w, h]: [f32; 4]| Canvas { from: ((x * s) as i32, (y * s) as i32), ..Canvas::new((w * s) as usize, (h * s) as usize, s) };
        Sheets { split: parts.is_some(), all: parts.map_or_else(|| vec![of([0.0, 0.0, size.0, size.1])], |p| p.map(of).into()) }
    }

    fn on(&mut self, part: usize) -> &mut Canvas {
        &mut self.all[if self.split { part } else { 0 }]
    }

    fn done(self) -> Parts {
        let mut all = self.all.into_iter().map(|c| c.pic);
        std::array::from_fn(|_| all.next())
    }
}

impl Canvas {
    fn new(w: usize, h: usize, s: f32) -> Canvas {
        Canvas { pic: Picture { w, h, rgba: vec![0; w * h * 4] }, s, from: (0, 0) }
    }

    fn blend(&mut self, x: i32, y: i32, c: [u8; 3], a: u8) {
        let (x, y) = (x - self.from.0, y - self.from.1);
        if x < 0 || y < 0 || x as usize >= self.pic.w || y as usize >= self.pic.h || a == 0 {
            return;
        }
        let i = (y as usize * self.pic.w + x as usize) * 4;
        let (k, under) = (u32::from(a), u32::from(self.pic.rgba[i + 3]));
        // Over what is there, also where that is see-through.
        let out = k + under * (255 - k) / 255;
        for (j, &v) in c.iter().enumerate() {
            self.pic.rgba[i + j] = ((u32::from(v) * k + u32::from(self.pic.rgba[i + j]) * under * (255 - k) / 255) / out).min(255) as u8;
        }
        self.pic.rgba[i + 3] = out as u8;
    }

    /// Fills every pixel within a shape; `d` is its distance in pixels, below zero inside.
    fn shape(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: [u8; 3], a: u8, d: impl Fn(f32, f32) -> f32) {
        for y in (y0.floor() as i32 - 2)..=(y1.ceil() as i32 + 2) {
            for x in (x0.floor() as i32 - 2)..=(x1.ceil() as i32 + 2) {
                let cover = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                self.blend(x, y, c, (cover * f32::from(a)) as u8);
            }
        }
    }

    /// A box with rounded corners (`top` and `bottom` radius), filled or only its outline.
    fn round(&mut self, r: [f32; 4], top: f32, bottom: f32, c: [u8; 3], a: u8, outline: Option<f32>) {
        let s = self.s;
        let [x, y, w, h] = r.map(|v| v * s);
        let (top, bottom) = ((top * s).min(w / 2.0).min(h / 2.0), (bottom * s).min(w / 2.0).min(h / 2.0));
        let line = outline.map(|o| (o * s).max(1.0));
        self.shape(x, y, x + w, y + h, c, a, move |px, py| {
            let r = if py < y + h / 2.0 { top } else { bottom };
            let qx = (px - (x + w / 2.0)).abs() - (w / 2.0 - r);
            let qy = (py - (y + h / 2.0)).abs() - (h / 2.0 - r);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            line.map_or(d, |t| d.max(-d - t))
        });
    }

    fn line(&mut self, a: (f32, f32), b: (f32, f32), thick: f32, c: [u8; 3]) {
        let s = self.s;
        let (a, b, half) = ((a.0 * s, a.1 * s), (b.0 * s, b.1 * s), (thick * s / 2.0).max(0.6));
        self.shape(a.0.min(b.0) - half, a.1.min(b.1) - half, a.0.max(b.0) + half, a.1.max(b.1) + half, c, 255, move |x, y| to_line((x, y), a, b) - half);
    }

    /// Your own picture, scaled into a square. Its white takes the colour of the place; other colours stay.
    fn paste(&mut self, p: &Picture, x: f32, y: f32, size: f32, c: [u8; 3]) {
        let s = self.s;
        let (x0, y0, n) = ((x * s).round() as i32, (y * s).round() as i32, ((size * s).round() as usize).max(1));
        if p.w == 0 || p.h == 0 {
            return;
        }
        for dy in 0..n {
            for dx in 0..n {
                // The mean of the pixels this one covers.
                let (ax, ay) = (dx * p.w / n, dy * p.h / n);
                let (bx, by) = (((dx + 1) * p.w / n).max(ax + 1), ((dy + 1) * p.h / n).max(ay + 1));
                let mut sum = [0u32; 4];
                for py in ay..by.min(p.h) {
                    for px in ax..bx.min(p.w) {
                        let at = (py * p.w + px) * 4;
                        let a = u32::from(p.rgba[at + 3]);
                        for k in 0..3 {
                            sum[k] += u32::from(p.rgba[at + k]) * a;
                        }
                        sum[3] += a;
                    }
                }
                let count = ((bx.min(p.w) - ax) * (by.min(p.h) - ay)) as u32;
                if sum[3] == 0 {
                    continue;
                }
                let own = [0, 1, 2].map(|k| (sum[k] / sum[3]) as u8);
                let colour = if own.iter().all(|&v| v > 240) { c } else { own };
                self.blend(x0 + dx as i32, y0 + dy as i32, colour, (sum[3] / count) as u8);
            }
        }
    }

    /// Returns where the next text would start, in units.
    fn text(&mut self, f: &Font, x: f32, base: f32, text: &str, size: f32, c: [u8; 3]) -> f32 {
        let s = self.s;
        let mut at = x * s;
        for ch in text.chars() {
            let (m, cover) = f.rasterize(ch, size * s);
            let (left, top) = (at.round() as i32 + m.xmin, (base * s).round() as i32 - m.height as i32 - m.ymin);
            for (i, &a) in cover.iter().enumerate() {
                self.blend(left + (i % m.width) as i32, top + (i / m.width) as i32, c, a);
            }
            at += m.advance_width;
        }
        at / s
    }

    /// The four face buttons by their signs, drawn: not every font has them.
    fn sign(&mut self, which: usize, cx: f32, cy: f32, r: f32) {
        self.sign_in(which, cx, cy, r, 2.4, [[124, 178, 232], [255, 105, 110], [232, 140, 200], [80, 220, 170]][which]);
    }

    fn sign_in(&mut self, which: usize, cx: f32, cy: f32, r: f32, thick: f32, c: [u8; 3]) {
        match which {
            0 => {
                self.line((cx - r * 0.8, cy - r * 0.8), (cx + r * 0.8, cy + r * 0.8), thick, c);
                self.line((cx - r * 0.8, cy + r * 0.8), (cx + r * 0.8, cy - r * 0.8), thick, c);
            }
            1 => {
                let s = self.s;
                let (x, y, r) = (cx * s, cy * s, r * s);
                self.shape(x - r, y - r, x + r, y + r, c, 255, move |px, py| ((px - x).hypot(py - y) - r).abs() - thick / 2.0 * s);
            }
            2 => {
                let r = r * 0.82;
                for (a, b) in [((-r, -r), (r, -r)), ((r, -r), (r, r)), ((r, r), (-r, r)), ((-r, r), (-r, -r))] {
                    self.line((cx + a.0, cy + a.1), (cx + b.0, cy + b.1), thick, c);
                }
            }
            _ => {
                let p = [(cx, cy - r - 0.5), (cx + r, cy + r * 0.7), (cx - r, cy + r * 0.7)];
                for i in 0..3 {
                    self.line(p[i], p[(i + 1) % 3], thick, c);
                }
            }
        }
    }
}

fn to_line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let k = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - k * dx).hypot(p.1 - a.1 - k * dy)
}

// ---- the strip ----

const WHITE_LINE: [u8; 3] = [255, 255, 255];
const PILL: [u8; 3] = [6, 14, 24];
const EDGE: [u8; 3] = [93, 123, 147];
const CAP: [u8; 3] = [27, 42, 58];
const ALT: [u8; 3] = [207, 228, 242];
const INK: [u8; 3] = [4, 18, 29];
const HIGH: f32 = 42.0;
const GAP: f32 = 7.0;
/// Pill rows before the pills are made smaller.
const ROWS: usize = 2;

/// Pictures for actions, drawn on a square of 28: lines, rings and dots.
enum Draw {
    L(&'static [(f32, f32)]),
    O(f32, f32, f32),
    D(f32, f32, f32),
}

/// The picture for what a label says; the first word found wins.
pub(crate) const WORDS: &[(&str, &str)] = &[
    ("left mb", "beam"), ("right mb", "beam"), ("grenade wheel", "grenade"), ("med wheel", "med"), ("grenade", "grenade"),
    ("fire mode", "dots"), ("tractor mode", "dots"), ("wheel", "dots"), ("fine aim", "aim"), ("breath", "aim"), ("aim", "aim"), ("fire", "fire"), ("click", "fire"),
    ("reload", "reload"), ("repool", "reload"), ("holster", "away"), ("put away", "away"), ("hide", "away"),
    ("rifle", "rifle"), ("pistol", "pistol"), ("gadget", "gadget"), ("med pen", "med"), ("heal", "med"), ("medication", "scroll"),
    ("push", "scroll"), ("pull", "scroll"), ("scroll", "scroll"), ("use", "hand"), ("menu", "scroll"),
    ("crouch", "crouch"), ("jump", "jump"), ("sprint", "run"), ("lean", "lean"), ("prone", "prone"),
    ("view", "view"), ("camera", "view"), ("zoom", "zoom"), ("laser", "laser"), ("light", "laser"),
    ("accept", "check"), ("reject", "close"), ("close", "close"), ("back", "return"), ("claude", "mic"), ("voice", "voice"),
    ("enter", "enter"), ("type", "enter"), ("chat", "chat"), ("sticky", "beam"), ("beam", "beam"),
    ("rotat", "rotate"), ("roll", "rotate"), ("turn", "rotate"), ("inventory", "box"), ("helmet", "helmet"),
    ("visor", "view"), ("quick transfer", "box"), ("drag", "hand"), ("leave", "run"), ("map", "menu"),
];

/// Every built-in picture's name.
pub(crate) const ART: &[&str] = &[
    "rifle", "pistol", "gadget", "med", "grenade", "crouch", "jump", "run", "prone", "lean", "hand", "zoom", "dots", "laser", "fire", "aim",
    "reload", "view", "check", "close", "mic", "voice", "chat", "enter", "return", "away", "scroll", "rotate", "beam", "box", "helmet", "menu",
];

fn icon_name<'a>(fonts: &'a Fonts, label: &str) -> &'a str {
    // Words of the game's own, in which a picture's name may stand by chance.
    if ["contract: ", "ground "].iter().any(|w| label.starts_with(w)) {
        return "";
    }
    let own = fonts.look.icons.iter().find(|w| label.contains(w.0.as_str())).map(|w| w.1.as_str());
    own.or_else(|| WORDS.iter().find(|w| label.contains(w.0)).map(|w| w.1)).unwrap_or("")
}

fn has_art(fonts: &Fonts, name: &str) -> bool {
    !art(name).is_empty() || fonts.look.pictures.contains_key(name)
}

fn art(name: &str) -> &'static [Draw] {
    use Draw::{D, L, O};
    match name {
        "grenade" => &[O(14.0, 17.0, 8.0), L(&[(10.0, 9.0), (10.0, 5.0), (18.0, 5.0), (18.0, 9.0)]), L(&[(18.0, 6.0), (23.0, 9.0), (23.0, 15.0)])],
        "rifle" => &[L(&[(2.0, 11.0), (22.0, 11.0), (26.0, 10.0), (26.0, 14.0), (17.0, 14.0), (15.0, 20.0), (11.0, 20.0), (12.0, 14.0), (9.0, 14.0), (5.0, 18.0), (2.0, 18.0), (2.0, 11.0)])],
        "pistol" => &[L(&[(4.0, 8.0), (24.0, 8.0), (24.0, 13.0), (15.0, 13.0), (13.0, 15.0), (13.0, 21.0), (6.0, 21.0), (8.0, 13.0), (4.0, 13.0), (4.0, 8.0)])],
        "gadget" => &[O(14.0, 14.0, 5.0), L(&[(14.0, 3.0), (14.0, 7.0)]), L(&[(14.0, 21.0), (14.0, 25.0)]), L(&[(3.0, 14.0), (7.0, 14.0)]), L(&[(21.0, 14.0), (25.0, 14.0)]), L(&[(6.0, 6.0), (9.0, 9.0)]), L(&[(19.0, 19.0), (22.0, 22.0)]), L(&[(22.0, 6.0), (19.0, 9.0)]), L(&[(6.0, 22.0), (9.0, 19.0)])],
        "med" => &[L(&[(11.0, 4.0), (17.0, 4.0), (17.0, 11.0), (24.0, 11.0), (24.0, 17.0), (17.0, 17.0), (17.0, 24.0), (11.0, 24.0), (11.0, 17.0), (4.0, 17.0), (4.0, 11.0), (11.0, 11.0), (11.0, 4.0)])],
        "crouch" => &[D(16.0, 6.0, 3.0), L(&[(14.0, 11.0), (10.0, 17.0), (18.0, 19.0), (16.0, 25.0)]), L(&[(14.0, 12.0), (21.0, 16.0)])],
        "jump" => &[D(14.0, 5.0, 3.0), L(&[(6.0, 8.0), (14.0, 13.0), (22.0, 8.0)]), L(&[(14.0, 13.0), (14.0, 18.0), (9.0, 22.0)]), L(&[(14.0, 18.0), (19.0, 22.0)]), L(&[(6.0, 26.0), (22.0, 26.0)])],
        "run" => &[D(18.0, 5.0, 3.0), L(&[(16.0, 10.0), (11.0, 18.0), (17.0, 21.0), (15.0, 27.0)]), L(&[(15.0, 11.0), (22.0, 16.0)]), L(&[(11.0, 18.0), (4.0, 21.0)]), L(&[(16.0, 10.0), (8.0, 12.0)])],
        "prone" => &[D(22.0, 11.0, 3.4), L(&[(2.0, 21.0), (14.0, 19.0), (20.0, 17.0)]), L(&[(2.0, 19.5), (19.0, 16.0)]), L(&[(19.0, 18.0), (20.0, 23.0), (25.0, 23.0)]), L(&[(1.0, 26.0), (27.0, 26.0)])],
        "lean" => &[D(9.0, 7.0, 3.0), L(&[(10.0, 12.0), (16.0, 25.0)]), L(&[(11.0, 14.0), (20.0, 15.0)])],
        "hand" => &[L(&[(9.0, 16.0), (9.0, 7.0), (11.0, 5.0), (13.0, 7.0), (13.0, 13.0), (13.0, 5.0), (15.0, 3.0), (17.0, 5.0), (17.0, 13.0), (17.0, 7.0), (19.0, 5.0), (21.0, 7.0), (21.0, 17.0), (19.0, 24.0), (14.0, 26.0), (9.0, 23.0), (5.0, 17.0), (7.0, 15.0), (9.0, 16.0)])],
        "zoom" => &[O(12.0, 12.0, 8.0), L(&[(18.0, 18.0), (25.0, 25.0)]), L(&[(9.0, 12.0), (15.0, 12.0)]), L(&[(12.0, 9.0), (12.0, 15.0)])],
        "dots" => &[D(6.0, 14.0, 2.6), D(14.0, 14.0, 2.6), D(22.0, 14.0, 2.6)],
        "laser" => &[L(&[(3.0, 14.0), (11.0, 14.0)]), L(&[(17.0, 14.0), (25.0, 14.0)]), L(&[(14.0, 5.0), (14.0, 11.0)]), L(&[(14.0, 17.0), (14.0, 23.0)]), L(&[(7.0, 7.0), (10.0, 10.0)]), L(&[(18.0, 18.0), (21.0, 21.0)]), L(&[(21.0, 7.0), (18.0, 10.0)]), L(&[(10.0, 18.0), (7.0, 21.0)])],
        "fire" => &[O(14.0, 14.0, 8.0), L(&[(14.0, 2.0), (14.0, 10.0)]), L(&[(14.0, 18.0), (14.0, 26.0)]), L(&[(2.0, 14.0), (10.0, 14.0)]), L(&[(18.0, 14.0), (26.0, 14.0)])],
        "aim" => &[O(14.0, 14.0, 9.0), D(14.0, 14.0, 2.4)],
        "reload" => &[L(&[(22.0, 9.0), (19.0, 6.0), (14.0, 4.5), (8.5, 6.5), (5.5, 11.0), (5.0, 15.0), (7.0, 20.0), (11.0, 23.0), (16.0, 23.5), (21.0, 21.0), (23.0, 17.0)]), L(&[(23.0, 3.0), (23.0, 10.0), (16.0, 10.0)])],
        "custom" => &[L(&[(18.0, 4.0), (14.0, 6.0), (12.0, 10.0), (13.0, 13.0), (4.0, 22.0), (7.0, 25.0), (16.0, 16.0), (20.0, 17.0), (24.0, 14.0), (25.0, 9.0), (21.0, 12.0), (17.0, 11.0), (16.0, 7.0), (18.0, 4.0)])],
        "view" => &[L(&[(2.0, 14.0), (7.0, 8.5), (14.0, 6.0), (21.0, 8.5), (26.0, 14.0), (21.0, 19.5), (14.0, 22.0), (7.0, 19.5), (2.0, 14.0)]), D(14.0, 14.0, 3.0)],
        "check" => &[L(&[(5.0, 15.0), (11.0, 21.0), (23.0, 8.0)])],
        "close" => &[L(&[(7.0, 7.0), (21.0, 21.0)]), L(&[(21.0, 7.0), (7.0, 21.0)])],
        "mic" => &[L(&[(10.0, 7.0), (12.0, 4.0), (16.0, 4.0), (18.0, 7.0), (18.0, 13.0), (16.0, 16.0), (12.0, 16.0), (10.0, 13.0), (10.0, 7.0)]), L(&[(6.0, 13.0), (8.0, 19.0), (14.0, 21.0), (20.0, 19.0), (22.0, 13.0)]), L(&[(14.0, 21.0), (14.0, 25.0)])],
        "voice" => &[L(&[(4.0, 11.0), (9.0, 11.0), (16.0, 5.0), (16.0, 23.0), (9.0, 17.0), (4.0, 17.0), (4.0, 11.0)]), L(&[(20.0, 10.0), (22.0, 14.0), (20.0, 18.0)]), L(&[(23.0, 7.0), (26.0, 14.0), (23.0, 21.0)])],
        "chat" => &[L(&[(4.0, 5.0), (24.0, 5.0), (24.0, 19.0), (12.0, 19.0), (6.0, 24.0), (6.0, 19.0), (4.0, 19.0), (4.0, 5.0)])],
        "return" => &[L(&[(8.0, 10.0), (18.0, 10.0), (22.0, 12.0), (23.0, 16.0), (22.0, 20.0), (18.0, 22.0), (10.0, 22.0)]), L(&[(13.0, 5.0), (8.0, 10.0), (13.0, 15.0)])],
        "enter" => &[L(&[(23.0, 6.0), (23.0, 15.0), (6.0, 15.0)]), L(&[(11.0, 10.0), (6.0, 15.0), (11.0, 20.0)])],
        "away" => &[L(&[(3.0, 15.0), (7.0, 10.0), (14.0, 8.0), (21.0, 10.0), (25.0, 15.0)]), L(&[(4.0, 24.0), (24.0, 4.0)])],
        "scroll" => &[L(&[(14.0, 4.0), (14.0, 24.0)]), L(&[(8.0, 10.0), (14.0, 4.0), (20.0, 10.0)]), L(&[(8.0, 18.0), (14.0, 24.0), (20.0, 18.0)])],
        "rotate" => &[L(&[(6.0, 11.0), (9.0, 7.0), (14.0, 5.5), (19.0, 7.0), (22.0, 10.0)]), L(&[(22.0, 4.0), (22.0, 10.0), (16.0, 10.0)]), L(&[(22.0, 17.0), (19.0, 21.0), (14.0, 22.5), (9.0, 21.0), (6.0, 18.0)]), L(&[(6.0, 24.0), (6.0, 18.0), (12.0, 18.0)])],
        "beam" => &[L(&[(3.0, 12.0), (10.0, 12.0), (13.0, 16.0), (8.0, 16.0), (6.0, 23.0), (3.0, 23.0), (3.0, 12.0)]), L(&[(15.0, 13.0), (26.0, 6.0)]), L(&[(16.0, 15.0), (26.0, 15.0)]), L(&[(15.0, 18.0), (26.0, 24.0)])],
        "box" => &[L(&[(5.0, 9.0), (23.0, 9.0), (23.0, 23.0), (5.0, 23.0), (5.0, 9.0)]), L(&[(5.0, 9.0), (8.0, 4.0), (20.0, 4.0), (23.0, 9.0)]), L(&[(11.0, 14.0), (17.0, 14.0)])],
        "helmet" => &[L(&[(5.0, 22.0), (5.0, 13.0), (8.0, 7.0), (14.0, 4.0), (20.0, 7.0), (23.0, 13.0), (23.0, 22.0), (5.0, 22.0)]), L(&[(9.0, 13.0), (19.0, 13.0), (19.0, 17.0), (9.0, 17.0), (9.0, 13.0)])],
        "menu" => &[L(&[(5.0, 8.0), (23.0, 8.0)]), L(&[(5.0, 14.0), (23.0, 14.0)]), L(&[(5.0, 20.0), (23.0, 20.0)])],
        _ => &[],
    }
}

/// A built-in picture, white on nothing, for the icons folder.
pub(crate) fn built_in(name: &str, size: usize) -> Picture {
    let mut cv = Canvas::new(size, size, size as f32 / 32.0);
    icon(&mut cv, None, name, 16.0, 16.0, 28.0, [255, 255, 255]);
    cv.pic
}

/// Draws a picture with its middle at (cx, cy), `size` across. Your own file goes before the built-in one.
fn icon(cv: &mut Canvas, fonts: Option<&Fonts>, name: &str, cx: f32, cy: f32, size: f32, c: [u8; 3]) {
    if let Some(p) = fonts.and_then(|f| f.look.pictures.get(name)) {
        return cv.paste(p, cx - size / 2.0, cy - size / 2.0, size, c);
    }
    let k = size / 28.0;
    let p = |x: f32, y: f32| (cx + (x - 14.0) * k, cy + (y - 14.0) * k);
    let s = cv.s;
    for d in art(name) {
        match d {
            Draw::L(points) => {
                for w in points.windows(2) {
                    cv.line(p(w[0].0, w[0].1), p(w[1].0, w[1].1), 2.3 * k, c);
                }
            }
            Draw::O(x, y, r) => {
                let (x, y) = p(*x, *y);
                let r = r * k;
                cv.round([x - r, y - r, r * 2.0, r * 2.0], r, r, c, 255, Some(2.3 * k));
            }
            Draw::D(x, y, r) => {
                let (x, y) = p(*x, *y);
                let r = (r * k).max(1.0 / s);
                cv.round([x - r, y - r, r * 2.0, r * 2.0], r, r, c, 255, None);
            }
        }
    }
}

fn short(i: usize) -> &'static str {
    match NAMES[i].0 {
        "create" => "CREATE",
        "options" => "OPTIONS",
        "fn-left" => "FN L",
        "fn-right" => "FN R",
        "back-left" => "L",
        "back-right" => "R",
        "mute" => "MUTE",
        "ls-up" => "LS \u{2191}",
        "ls-down" => "LS \u{2193}",
        "ls-left" => "LS \u{2194}",
        "ls-right" => "LS \u{2192}",
        _ => NAMES[i].1,
    }
}

const CAPS: f32 = 12.0;

/// How wide a button's mark is.
fn mark_width(fonts: &Fonts, i: usize) -> f32 {
    match NAMES[i].0 {
        "cross" | "circle" | "square" | "triangle" | "up" | "down" | "left" | "right" => 28.0,
        "touchpad" => 36.0,
        "back-left" | "back-right" => 40.0,
        _ => (width(&fonts.bold, short(i), CAPS) + 18.0).max(36.0),
    }
}

/// A combination reads from the button held first.
fn in_order(set: u32) -> impl Iterator<Item = usize> {
    let first = ["l1", "create", "options", "mute", "ps"].iter().fold(0, |a, n| a | buttons::bit(n));
    let then = buttons::bit("r1") & !first;
    buttons::each(set & first).chain(buttons::each(set & then)).chain(buttons::each(set & !first & !then))
}

const PLUS: f32 = 18.0;

fn marks_width(fonts: &Fonts, set: u32) -> f32 {
    let n = set.count_ones() as f32;
    buttons::each(set).map(|i| mark_width(fonts, i)).sum::<f32>() + (n - 1.0).max(0.0) * PLUS
}

fn plus(cv: &mut Canvas, fonts: &Fonts, x: f32, mid: f32) {
    cv.text(&fonts.bold, x + (PLUS - width(&fonts.bold, "+", 18.0)) / 2.0, mid + 6.0, "+", 18.0, WHITE);
}

/// One button's mark, its middle line at `mid`.
fn mark(cv: &mut Canvas, fonts: &Fonts, i: usize, x: f32, mid: f32) {
    let w = mark_width(fonts, i);
    let name = NAMES[i].0;
    let ring = |cv: &mut Canvas, r: [f32; 4], top: f32, bottom: f32| {
        cv.round(r, top, bottom, CAP, 255, None);
        cv.round(r, top, bottom, EDGE, 255, Some(1.3));
    };
    match name {
        "cross" | "circle" | "square" | "triangle" => {
            ring(cv, [x, mid - 14.0, 28.0, 28.0], 14.0, 14.0);
            cv.sign(i, x + 14.0, mid, 6.4);
        }
        "up" | "down" | "left" | "right" => {
            let cx = x + 14.0;
            // The cross, edged, then filled, then the arm that counts.
            cv.round([cx - 5.5, mid - 14.0, 11.0, 28.0], 3.0, 3.0, EDGE, 255, None);
            cv.round([cx - 14.0, mid - 5.5, 28.0, 11.0], 3.0, 3.0, EDGE, 255, None);
            cv.round([cx - 4.2, mid - 12.7, 8.4, 25.4], 2.0, 2.0, CAP, 255, None);
            cv.round([cx - 12.7, mid - 4.2, 25.4, 8.4], 2.0, 2.0, CAP, 255, None);
            let (dx, dy) = match name {
                "up" => (0.0, -1.0),
                "down" => (0.0, 1.0),
                "left" => (-1.0, 0.0),
                _ => (1.0, 0.0),
            };
            cv.round([cx + dx * 8.5 - 4.2, mid + dy * 8.5 - 4.2, 8.4, 8.4], 2.0, 2.0, WHITE, 255, None);
        }
        "touchpad" => {
            cv.round([x + 1.0, mid - 9.0, 34.0, 18.0], 5.0, 7.0, CAP, 255, None);
            cv.round([x + 1.0, mid - 9.0, 34.0, 18.0], 5.0, 7.0, WHITE, 255, Some(1.6));
        }
        _ => {
            // Shoulder buttons are rounder above, the rest are lozenges.
            let trigger = matches!(name, "l1" | "l2" | "r1" | "r2");
            let (top, bottom) = if trigger { (11.0, 4.0) } else { (11.0, 11.0) };
            ring(cv, [x, mid - 11.0, w, 22.0], top, bottom);
            let text = short(i);
            let tw = width(&fonts.bold, text, CAPS);
            if name.starts_with("back-") {
                // A paddle: its letter beside a wedge.
                let left = name == "back-left";
                let (tx, wx) = if left { (x + 23.0, x + 10.0) } else { (x + 10.0, x + 23.0) };
                for k in 0..8 {
                    let k = k as f32;
                    let (from, to) = if left { (wx, wx + k) } else { (wx + 7.0 - k, wx + 7.0) };
                    cv.line((from, mid - 3.5 + k), (to, mid - 3.5 + k), 1.2, WHITE);
                }
                cv.text(&fonts.bold, tx, mid + 4.5, text, CAPS, WHITE);
            } else {
                cv.text(&fonts.bold, x + (w - tw) / 2.0, mid + 4.5, text, CAPS, WHITE);
            }
        }
    }
}

/// The marks of a set of buttons; `either` puts a stroke between them instead of a plus.
fn marks(cv: &mut Canvas, fonts: &Fonts, mut x: f32, mid: f32, set: u32, either: bool) -> f32 {
    for (n, i) in in_order(set).enumerate() {
        if n > 0 {
            if either {
                cv.text(&fonts.bold, x + 6.0, mid + 5.0, "/", 14.0, SOFT);
            } else {
                plus(cv, fonts, x, mid);
            }
            x += PLUS;
        }
        mark(cv, fonts, i, x, mid);
        x += mark_width(fonts, i);
    }
    x
}

/// One thing a button does: how it is pressed, and what comes of it.
struct Part {
    how: &'static str,
    label: String,
    mark: Option<crate::hud::Mark>,
}

struct Pill {
    buttons: u32,
    either: bool,
    parts: Vec<Part>,
    /// Every row of it is known by now.
    known: bool,
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// What a row says, split into its ways of pressing: "reload / hold: holster / 2x: repool".
fn parts(c: &Chip) -> Vec<Part> {
    let mut how: &'static str = match c.how.as_str() {
        "hold" => "hold",
        "x2" => "2x",
        _ => "",
    };
    let marked = c.label.replace(" / hold: ", "\nhold: ").replace(" / 2x: ", "\n2x: ").replace(" / press: ", "\npress: ");
    let mut all = marked
        .split('\n')
        .map(|l| {
            let mut l = l;
            for (start, way) in [("hold: ", "hold"), ("2x: ", "2x"), ("press: ", "press")] {
                if let Some(rest) = l.strip_prefix(start) {
                    (l, how) = (rest, way);
                }
            }
            Part { how: std::mem::take(&mut how), label: capital(l), mark: None }
        })
        .collect::<Vec<_>>();
    // What is on belongs to the first thing the row does.
    if let Some(p) = all.first_mut() {
        p.mark = c.mark;
    }
    all
}

/// One pill for each button, with all it does.
fn pills(chips: &[Chip]) -> Vec<Pill> {
    let mut all: Vec<Pill> = Vec::new();
    for c in chips {
        match all.iter_mut().find(|p| p.buttons == c.buttons && !p.either && !c.either) {
            Some(p) => {
                p.parts.extend(parts(c));
                p.known &= c.known;
            }
            None => all.push(Pill { buttons: c.buttons, either: c.either, parts: parts(c), known: c.known }),
        }
    }
    all
}

/// The buttons a pill shows, and whether it starts with "+" because a layer button is held.
fn shown(p: &Pill, held: u32) -> (u32, bool) {
    let rest = p.buttons & !held;
    if held == 0 || p.buttons == held || rest == 0 {
        (p.buttons, false)
    } else {
        (rest, true)
    }
}

const ICON: f32 = 22.0;

fn how_width(fonts: &Fonts, how: &str) -> f32 {
    match how {
        "" => 0.0,
        "hold" => 22.0,
        "2x" => width(&fonts.bold, "2\u{d7}", 13.0) + 7.0,
        _ => width(&fonts.bold, "PRESS", 11.0) + 7.0,
    }
}

fn part_width(fonts: &Fonts, p: &Part, first: bool) -> f32 {
    let (font, size) = if first { (&fonts.bold, 18.5) } else { (&fonts.text, 15.5) };
    let art = if has_art(fonts, icon_name(fonts, &p.label.to_lowercase())) { ICON + 5.0 } else { 0.0 };
    // A guess keeps its dot and question mark; what the game says is on has its own filled ground.
    let guess = if p.mark.is_some_and(|m| m.assumed) { 28.0 } else { 0.0 };
    how_width(fonts, p.how) + art + width(font, &p.label, size) + guess
}

fn pill_width(fonts: &Fonts, p: &Pill, held: u32) -> f32 {
    let (set, lead) = shown(p, held);
    let parts: f32 = p.parts.iter().enumerate().map(|(n, part)| part_width(fonts, part, n == 0) + if n > 0 { 17.0 } else { 0.0 }).sum();
    7.0 + if lead { PLUS } else { 0.0 } + marks_width(fonts, set) + 7.0 + parts + 13.0
}

/// The part of a pill a press is on: the plain one, or the hold once held long enough.
fn pressed_part(p: &Pill, long: bool) -> usize {
    let held = p.parts.iter().position(|part| part.how == "hold");
    let plain = p.parts.iter().position(|part| part.how != "hold" && part.how != "2x");
    if long { held.or(plain) } else { plain }.unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
fn pill(cv: &mut Canvas, fonts: &Fonts, p: &Pill, held: u32, x: f32, y: f32, accent: [u8; 3], lit: Option<bool>) {
    let w = pill_width(fonts, p, held);
    cv.round([x, y, w, HIGH], HIGH / 2.0, HIGH / 2.0, PILL, 150, None);
    cv.round([x, y, w, HIGH], HIGH / 2.0, HIGH / 2.0, [140, 190, 220], 60, Some(1.0));
    if lit.is_some() {
        cv.round([x, y, w, HIGH], HIGH / 2.0, HIGH / 2.0, accent, 70, None);
        cv.round([x, y, w, HIGH], HIGH / 2.0, HIGH / 2.0, accent, 255, Some(2.4));
    }
    pill_words(cv, fonts, p, held, x, y, accent, lit);
}

/// What stands on a pill, without its ground.
#[allow(clippy::too_many_arguments)]
fn pill_words(cv: &mut Canvas, fonts: &Fonts, p: &Pill, held: u32, x: f32, y: f32, accent: [u8; 3], lit: Option<bool>) {
    let mid = y + HIGH / 2.0;
    let on_part = lit.map(|long| pressed_part(p, long));
    let (set, lead) = shown(p, held);
    let mut at = x + 7.0;
    if lead {
        plus(cv, fonts, at, mid);
        at += PLUS;
    }
    at = marks(cv, fonts, at, mid, set, p.either) + 7.0;
    for (n, part) in p.parts.iter().enumerate() {
        if n > 0 {
            cv.round([at + 7.0, mid - 13.0, 2.0, 26.0], 0.0, 0.0, WHITE_LINE, 255, None);
            at += 17.0;
        }
        // Known to be on: filled like a chosen chip.
        if part.mark.is_some_and(|m| m.on && !m.assumed) {
            let wide = part_width(fonts, part, n == 0) + 12.0;
            cv.round([at - 6.0, y + 3.0, wide, HIGH - 6.0], (HIGH - 6.0) / 2.0, (HIGH - 6.0) / 2.0, accent, 120, None);
            cv.round([at - 6.0, y + 3.0, wide, HIGH - 6.0], (HIGH - 6.0) / 2.0, (HIGH - 6.0) / 2.0, accent, 255, Some(1.6));
        }
        if on_part == Some(n) {
            let wide = part_width(fonts, part, n == 0) + 12.0;
            cv.round([at - 6.0, y + 3.0, wide, HIGH - 6.0], (HIGH - 6.0) / 2.0, (HIGH - 6.0) / 2.0, WHITE, 70, None);
            cv.round([at - 6.0, y + 3.0, wide, HIGH - 6.0], (HIGH - 6.0) / 2.0, (HIGH - 6.0) / 2.0, WHITE, 255, Some(1.6));
        }
        // The grenade and med pen wheels have colours of their own.
        let low = part.label.to_lowercase();
        let wheel = if low.contains("grenade wheel") {
            Some(fonts.look.colour("grenade", [255, 128, 40]))
        } else if low.contains("med wheel") {
            Some(fonts.look.colour("med", [70, 230, 130]))
        } else {
            None
        };
        let line = wheel.unwrap_or(WHITE);
        match part.how {
            "" => {}
            "hold" => {
                // An arrow down onto a line: keep it pressed.
                let cx = at + 9.0;
                cv.line((cx, mid - 9.0), (cx, mid + 3.0), 2.4, line);
                cv.line((cx - 5.0, mid - 2.0), (cx, mid + 3.0), 2.4, line);
                cv.line((cx + 5.0, mid - 2.0), (cx, mid + 3.0), 2.4, line);
                cv.line((cx - 7.0, mid + 8.0), (cx + 7.0, mid + 8.0), 2.4, line);
            }
            "2x" => {
                cv.text(&fonts.bold, at, mid + 5.0, "2\u{d7}", 13.0, WHITE);
            }
            _ => {
                cv.text(&fonts.bold, at, mid + 4.0, "PRESS", 11.0, ALT);
            }
        }
        at += how_width(fonts, part.how);
        let name = icon_name(fonts, &low);
        if has_art(fonts, name) {
            icon(cv, Some(fonts), name, at + ICON / 2.0, mid, ICON, wheel.unwrap_or(accent));
            at += ICON + 5.0;
        }
        at = if n == 0 { cv.text(&fonts.bold, at, mid + 6.0, &part.label, 18.5, line) } else { cv.text(&fonts.text, at, mid + 5.0, &part.label, 15.5, wheel.unwrap_or(ALT)) };
        if let Some(m) = part.mark.filter(|m| m.assumed) {
            let cx = at + 12.0;
            cv.round([cx - 6.0, mid - 6.0, 12.0, 12.0], 6.0, 6.0, if m.on { [70, 230, 130] } else { SOFT }, 255, (!m.on).then_some(2.0));
            cv.text(&fonts.bold, cx + 8.0, mid + 5.0, "?", 12.0, SOFT);
            at += 28.0;
        }
    }
}

/// As `places`, or with `split`: the first tiles on one row, the rest on the next, both in the middle.
fn arrange(widths: &[f32], k: f32, split: usize) -> Vec<(f32, usize)> {
    if split == 0 || split >= widths.len() {
        return places(widths, k);
    }
    let room = (WIDTH - 32.0) / k;
    let mut all = Vec::new();
    for (row, set) in [&widths[..split], &widths[split..]].into_iter().enumerate() {
        let mut x = (room - set.iter().sum::<f32>() - GAP * (set.len() - 1) as f32).max(0.0) / 2.0;
        for w in set {
            all.push((x, row));
            x += w + GAP;
        }
    }
    all
}

/// Where each pill goes at size `k`: left, row.
fn places(widths: &[f32], k: f32) -> Vec<(f32, usize)> {
    let room = (WIDTH - 32.0) / k;
    let (mut x, mut row) = (0.0, 0);
    widths
        .iter()
        .map(|&w| {
            if x > 0.0 && x + w > room {
                (x, row) = (0.0, row + 1);
            }
            let at = (x, row);
            x += w + GAP;
            at
        })
        .collect()
}

fn mode_name(p: &Panel) -> String {
    let mut name = capital(&p.badge.to_lowercase());
    if p.badge.starts_with("HOLD ") {
        name = format!("Hold {}", &p.badge[5..]);
    }
    if !p.sub.is_empty() {
        name = format!("{name} \u{b7} {}", p.sub.to_lowercase());
    }
    name.replace(" nav", " NAV").replace(" scm", " SCM").replace("Zero-g", "Zero G").replace("zero-g", "Zero G").replace("mobiglas", "mobiGlas").replace("Mobiglas", "mobiGlas")
}

/// A halo and a ring round a tile that wants attention.
fn glow(cv: &mut Canvas, rect: [f32; 4], colour: [u8; 3], bright: bool) {
    let [x, y, w, h] = rect;
    let full = if bright { 255 } else { 90 };
    for i in (1..=4).rev() {
        let g = i as f32 * 2.0;
        cv.round([x - g, y - g, w + 2.0 * g, h + 2.0 * g], h / 2.0 + g, h / 2.0 + g, colour, full / (i + 2), Some(3.0));
    }
    cv.round(rect, h / 2.0, h / 2.0, colour, full, Some(3.0));
}

/// What matters for the moment, in a row of its own in the middle.
fn alerts(cv: &mut Canvas, fonts: &Fonts, p: &Panel, middle: f32, y: f32, accent: [u8; 3]) {
    let pops = pills(&p.pops);
    let widths: Vec<f32> = pops.iter().map(|x| pill_width(fonts, x, 0)).collect();
    let mut x = middle - (widths.iter().map(|w| w + GAP).sum::<f32>() - GAP) / 2.0;
    for (one, wide) in pops.iter().zip(&widths) {
        cv.round([x, y, *wide, HIGH], HIGH / 2.0, HIGH / 2.0, [DEEP[0], DEEP[1], DEEP[2]], DEEP[3], None);
        pill(cv, fonts, one, 0, x, y, accent, None);
        if let Some((_, colour)) = p.glow.filter(|g| one.buttons != 0 && g.0 & one.buttons == one.buttons) {
            glow(cv, [x, y, *wide, HIGH], colour, p.beat);
        }
        x += wide + GAP;
    }
}

/// From one picture of the strip to the next, `k` 0 to 1: they stand on the same bottom line, and what is
/// newly there rises into place.
pub fn between(old: &Picture, new: &Picture, k: f32) -> Picture {
    let k = k.clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - k) * (1.0 - k);
    let (w, h) = (new.w, new.h);
    let rise = ((1.0 - ease) * 10.0) as usize;
    let grown = h.saturating_sub(old.h);
    let mut rgba = vec![0; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let at = (y * w + x) * 4;
            let ny = if y < grown { y.checked_sub(rise) } else { Some(y) };
            let a = ny.map_or([0; 4], |ny| new.rgba[(ny * w + x) * 4..][..4].try_into().expect("four"));
            // Both around the same middle: one design may be wider than another.
            let ox = (x + old.w / 2).checked_sub(w / 2).filter(|ox| *ox < old.w);
            let b: [u8; 4] = match ((y + old.h).checked_sub(h), ox) {
                (Some(oy), Some(ox)) => old.rgba[(oy * old.w + ox) * 4..][..4].try_into().expect("four"),
                _ => [0; 4],
            };
            for i in 0..4 {
                rgba[at + i] = (f32::from(b[i]) + (f32::from(a[i]) - f32::from(b[i])) * ease) as u8;
            }
        }
    }
    Picture { w, h, rgba }
}

/// The setting with the design for a situation of its own.
pub fn design_key(place: crate::map::Context) -> Option<&'static str> {
    use crate::map::Context::*;
    match place {
        Foot | Eva => Some("hud.design_foot"),
        Ship | Turret => Some("hud.design_ship"),
        Car => Some("hud.design_car"),
        Safe | Menu | Bag | Mobi | Seated => None,
    }
}

/// The strip, with above it the tiles that are up for the moment.
pub fn strip(fonts: &Fonts, p: &Panel, scale: f32) -> Picture {
    strip_on(fonts, p, scale, WIDTH)
}

/// The HUD in its parts, each a picture of its own that can stand anywhere. A design that cannot be taken apart
/// is all in the first one.
pub fn apart(fonts: &Fonts, p: &Panel, scale: f32, span: f32) -> Parts {
    if compact::fits(p) {
        match fonts.design {
            Design::Ring | Design::Keys | Design::Orbit | Design::Core | Design::Cluster => return ring::draw(fonts, p, scale, true),
            Design::Line => return line::draw(fonts, p, scale, true),
            Design::Compact => return compact::parts(fonts, p, scale, true),
            Design::Rails => {
                let [middle, left, right] = rails::parts(fonts, p, scale, span.max(WIDTH * 0.75)).map(Some);
                return [middle, left, right, None];
            }
            Design::Strip => {}
        }
    }
    [Some(strip_on(fonts, p, scale, span)), None, None, None]
}

/// Whether the chosen design shows this, and not the strip in its place.
pub fn fits(p: &Panel) -> bool {
    compact::fits(p)
}

/// The pictures for the screen: whole, or in parts. The rails' sides are always apart.
pub fn on_screen(fonts: &Fonts, p: &Panel, scale: f32, span: f32, split: bool) -> Parts {
    if split && fonts.design.splits() || fonts.design == Design::Rails {
        return apart(fonts, p, scale, span);
    }
    [Some(strip_on(fonts, p, scale, span)), None, None, None]
}

/// The same for a screen `span` units wide, which only the rails use.
pub fn strip_on(fonts: &Fonts, p: &Panel, scale: f32, span: f32) -> Picture {
    // A setup menu is a list: only the strip shows it.
    if compact::fits(p) {
        match fonts.design {
            Design::Compact => return compact::parts(fonts, p, scale, false)[0].take().expect("one piece"),
            Design::Ring | Design::Keys | Design::Orbit | Design::Core | Design::Cluster => return ring::draw(fonts, p, scale, false)[0].take().expect("one piece"),
            Design::Line => return line::draw(fonts, p, scale, false)[0].take().expect("one piece"),
            Design::Rails => return rails::draw(fonts, p, scale, span.max(WIDTH * 0.75)),
            Design::Strip => {}
        }
    }
    let under = body_of(fonts, p, scale);
    // The room above is there whether or not anything is in it: a window that changes size as a tile
    // comes and goes flickers.
    let top = HIGH + 20.0;
    if p.pops.is_empty() {
        let extra = (top * scale) as usize;
        let mut pic = Picture { w: under.w, h: extra + under.h, rgba: vec![0; under.w * extra * 4] };
        pic.rgba.extend_from_slice(&under.rgba);
        return pic;
    }
    let pills = pills(&p.pops);
    let widths: Vec<f32> = pills.iter().map(|x| pill_width(fonts, x, 0)).collect();
    let (w, extra) = (under.w, (top * scale) as usize);
    let mut cv = Canvas::new(w, extra, scale);
    let all = widths.iter().sum::<f32>() + GAP * (widths.len() - 1) as f32;
    let mut x = (WIDTH - all) / 2.0;
    for (one, wide) in pills.iter().zip(&widths) {
        cv.round([x, 8.0, *wide, HIGH], HIGH / 2.0, HIGH / 2.0, [DEEP[0], DEEP[1], DEEP[2]], DEEP[3], None);
        pill(&mut cv, fonts, one, 0, x, 8.0, fonts.look.accent(p.accent), None);
        if let Some((_, colour)) = p.glow.filter(|g| one.buttons != 0 && g.0 & one.buttons == one.buttons) {
            glow(&mut cv, [x, 8.0, *wide, HIGH], colour, p.beat);
        }
        x += wide + GAP;
    }
    let mut pic = cv.pic;
    pic.rgba.extend_from_slice(&under.rgba);
    pic.h += under.h;
    pic
}

fn body_of(fonts: &Fonts, p: &Panel, scale: f32) -> Picture {
    let pills = pills(&p.chips);
    let widths: Vec<f32> = pills.iter().map(|x| pill_width(fonts, x, p.held)).collect();
    // Two rows: the pills get smaller before a third row is opened.
    let fits = |k: &f32| arrange(&widths, *k, p.split).last().is_none_or(|a| a.1 < ROWS);
    let k = [1.0, 0.95, 0.9, 0.85, 0.8].into_iter().find(fits).unwrap_or(0.8);
    let at = arrange(&widths, k, p.split);
    let rows = at.last().map_or(0, |a| a.1 + 1);
    // The rows keep their height as the pills get smaller: a word more, NAV say, must not move the strip.
    let body = 46.0 + rows as f32 * (HIGH + GAP);
    let high = body + if p.legend.is_empty() && p.status.is_empty() { 8.0 } else { 40.0 };
    let (w, h) = ((WIDTH * scale) as usize, (high * scale) as usize);
    let mut cv = Canvas::new(w, h, scale);
    let accent = fonts.look.accent(p.accent);
    cv.round([0.0, 0.0, WIDTH, high], 26.0, 26.0, [DEEP[0], DEEP[1], DEEP[2]], DEEP[3], None);
    cv.round([0.0, 0.0, WIDTH, high], 26.0, 26.0, accent, 90, Some(1.2));

    // The mode: its own colour, its picture and its name.
    let name = if p.sub == "ITEM" { mode_name(p).replace(" \u{b7} item", "") } else { mode_name(p) };
    let art = if p.icon.is_empty() { 0.0 } else { 27.0 };
    let badge = 26.0 + art + width(&fonts.bold, &name, 17.0);
    cv.round([16.0, 9.0, badge, 30.0], 15.0, 15.0, accent, 255, None);
    if !p.icon.is_empty() {
        icon(&mut cv, Some(fonts), p.icon, 16.0 + 13.0 + 11.0, 24.0, 22.0, INK);
    }
    cv.text(&fonts.bold, 16.0 + 13.0 + art, 30.0, &name, 17.0, INK);
    if p.sub == "ITEM" {
        let x = 16.0 + badge + 8.0;
        let title = width(&fonts.bold, "Held item", 17.0);
        let clicks = [("r2", "Left click"), ("l2", "Right click")];
        let w = 38.0 + title + clicks.iter().map(|(b, l)| 22.0 + marks_width(fonts, crate::buttons::bit(b)) + 7.0 + width(&fonts.bold, l, 15.0)).sum::<f32>() + 14.0;
        cv.round([x, 6.0, w, 36.0], 18.0, 18.0, PILL, 200, None);
        cv.round([x, 6.0, w, 36.0], 18.0, 18.0, AMBER, 255, Some(1.6));
        icon(&mut cv, Some(fonts), "hand", x + 22.0, 24.0, 22.0, AMBER);
        let mut at = cv.text(&fonts.bold, x + 38.0, 30.0, "Held item", 17.0, AMBER);
        for (b, l) in clicks {
            cv.round([at + 10.0, 12.0, 2.0, 24.0], 0.0, 0.0, WHITE_LINE, 255, None);
            at += 22.0;
            at = marks(&mut cv, fonts, at, 24.0, crate::buttons::bit(b), false) + 7.0;
            at = cv.text(&fonts.bold, at, 29.0, l, 15.0, WHITE);
        }
    }
    if let Some(hint) = p.hint {
        cv.text(&fonts.text, 16.0 + badge + 14.0, 30.0, hint, 15.0, AMBER);
    }

    // What the buttons do.
    cv.s = scale * k;
    for (x, (left, row)) in pills.iter().zip(&at) {
        let (px, py) = (16.0 / k + left, (46.0 + *row as f32 * (HIGH + GAP) + HIGH * (1.0 - k) / 2.0) / k);
        // What you press is lit where it stands; after the hold's wait, its hold part.
        let lit = p.down & x.buttons & !p.held != 0 && x.buttons & p.down == x.buttons;
        pill(&mut cv, fonts, x, p.held, px, py, accent, lit.then_some(p.long & x.buttons == x.buttons));
        if let Some((_, colour)) = p.glow.filter(|g| g.0 == x.buttons) {
            glow(&mut cv, [px, py, pill_width(fonts, x, p.held), HIGH], colour, p.beat);
        }
    }
    cv.s = scale;

    // The legend of the layers, in the middle, with the app's own word at the right end.
    let tab_width = |t: &crate::hud::Tab| {
        let keys = if t.buttons == 0 { 0.0 } else { marks_width(fonts, t.buttons) + 7.0 };
        keys + width(&fonts.text, &tab_name(t.name), 16.0) + 24.0 + if t.name == "BACK" { 23.0 } else { 0.0 }
    };
    let total: f32 = p.legend.iter().map(|t| tab_width(t) + 6.0).sum();
    let status = width(&fonts.text, &p.status, 14.0);
    let mut x = ((WIDTH - total) / 2.0).min(WIDTH - 24.0 - status - total).max(16.0);
    let mid = body + 17.0;
    for tab in &p.legend {
        let w = tab_width(tab);
        let (fill, a) = if tab.active { (accent, 255) } else { (PILL, 150) };
        cv.round([x, mid - 16.0, w, 32.0], 16.0, 16.0, fill, a, None);
        let mut at = x + 12.0;
        if tab.buttons != 0 {
            at = marks(&mut cv, fonts, at, mid, tab.buttons, tab.name != "OFF / ON" && tab.name != "BACK") + 7.0;
        }
        if tab.name == "BACK" {
            cv.round([x, mid - 16.0, w, 32.0], 16.0, 16.0, accent, 255, Some(1.5));
            icon(&mut cv, Some(fonts), "return", at + 8.0, mid, 18.0, accent);
            at += 23.0;
        }
        cv.text(&fonts.text, at, mid + 5.0, &tab_name(tab.name), 16.0, if tab.active { INK } else if tab.name == "BACK" { WHITE } else { SOFT });
        x += w + 6.0;
    }
    cv.text(&fonts.text, (WIDTH - 20.0 - status).max(x), mid + 5.0, &p.status, 14.0, SOFT);
    cv.pic
}

fn tab_name(name: &str) -> String {
    match name {
        "MOBIGLAS" => "mobiGlas".to_owned(),
        n => capital(&n.to_lowercase()),
    }
}

/// A small box of its own around one line, as wide as the line needs.
pub fn boxed(fonts: &Fonts, line: &str, red: bool, scale: f32) -> Picture {
    const SIZE: f32 = 15.0;
    let (wide, high) = (width(&fonts.word, line, SIZE) + 28.0, 28.0);
    let (w, h) = ((wide * scale) as usize, (high * scale) as usize);
    let mut cv = Canvas::new(w, h, scale);
    cv.round([0.0, 0.0, wide, high], 14.0, 14.0, [DEEP[0], DEEP[1], DEEP[2]], DEEP[3], None);
    cv.text(&fonts.word, 14.0, 19.0, line, SIZE, if red { RED } else { WHITE });
    cv.pic
}

/// A ship's systems as you take its seat, `t` seconds after: line by line, each with how it stands.
pub fn checks(fonts: &Fonts, lines: &[crate::moments::Check], t: f32, light: [u8; 3], scale: f32) -> Picture {
    const CELL: f32 = 128.0;
    const LINE: f32 = 15.0;
    let (wide, high) = (2.0 * CELL + 16.0, 3.0 * LINE + 6.0);
    let mut cv = Canvas::new((wide * scale) as usize, (high * scale) as usize, scale);
    let there = lines.iter().enumerate().map(|(n, l)| (n, l, t - 0.38 - 0.25 * n as f32)).filter(|l| l.2 > 0.0);
    let grown = ((t - 0.15) / 0.2).clamp(0.0, 1.0);
    if lines.is_empty() || grown <= 0.0 {
        return cv.pic;
    }
    cv.round([wide / 2.0 * (1.0 - grown), 0.0, wide * grown, high], 8.0, 8.0, PILL, 214, None);
    for (n, line, since) in there {
        // Down the left column first.
        let (x, base) = (12.0 + (CELL - 4.0) * (n / 3) as f32, 15.0 + LINE * (n % 3) as f32);
        let end = cv.text(&fonts.text, x, base, line.what, 12.5, WHITE);
        let how = width(&fonts.bold, &line.how, 12.5);
        let right = x + CELL - 16.0;
        let room = ((right - how - 5.0 - end) / 5.0).max(0.0);
        for d in 0..(since * 42.0).min(room) as usize {
            cv.round([end + 4.0 + d as f32 * 5.0, base - 3.0, 2.0, 2.0], 1.0, 1.0, SOFT, 150, None);
        }
        if since > 0.22 {
            cv.text(&fonts.bold, right - how, base, &line.how, 12.5, match line.good { Some(true) => light, Some(false) => RED, None => AMBER });
        }
    }
    cv.pic
}

/// The chat's own window: who said what, the newest at the bottom. `true` marks your own words.
pub fn chat(fonts: &Fonts, said: &[(bool, String)], scale: f32) -> Picture {
    chat_with(fonts, said, "CLAUDE", scale)
}

/// The same box, with another name for the one who answers.
pub fn chat_with(fonts: &Fonts, said: &[(bool, String)], other: &str, scale: f32) -> Picture {
    const W: f32 = 430.0;
    const LINE: f32 = 19.0;
    const MOST: usize = 18;
    let mut lines: Vec<([u8; 3], String)> = Vec::new();
    for (mine, text) in said {
        let (name, colour) = if *mine { ("YOU: ", AMBER) } else { ("", WHITE) };
        let name = if *mine { name.to_owned() } else { format!("{other}: ") };
        lines.extend(crate::testing::wrap(&format!("{name}{text}"), 56).into_iter().map(|l| (colour, l)));
    }
    let lines = &lines[lines.len().saturating_sub(MOST)..];
    let high = 38.0 + LINE * lines.len().max(1) as f32;
    let (w, h) = ((W * scale) as usize, (high * scale) as usize);
    let mut cv = Canvas::new(w, h, scale);
    cv.round([0.0, 0.0, W, high], 18.0, 18.0, [DEEP[0], DEEP[1], DEEP[2]], DEEP[3], None);
    cv.text(&fonts.key, 12.0, 20.0, "CHAT", 14.0, CYAN);
    for (i, (colour, line)) in lines.iter().enumerate() {
        cv.text(&fonts.word, 12.0, 42.0 + LINE * i as f32, line, 16.0, *colour);
    }
    cv.pic
}

/// The line on top of the pad's keyboard, for speech.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spoken {
    pub now: crate::voice::dictate::Now,
    /// The words so far, or what went wrong.
    pub line: String,
    /// The last words can be taken back.
    pub back: bool,
}

/// The end of a text that is too long for its place.
fn tail(f: &Font, text: &str, size: f32, room: f32) -> String {
    if width(f, text, size) <= room {
        return text.to_owned();
    }
    let mut from = text.char_indices().map(|c| c.0);
    from.find(|&i| width(f, &text[i..], size) + size <= room).map_or_else(String::new, |i| format!("\u{2026}{}", &text[i..]))
}

/// The pad's keyboard, with one key marked.
pub fn keyboard(fonts: &Fonts, marked: (usize, usize), spoken: &Spoken, scale: f32) -> Picture {
    use crate::voice::dictate::Now;
    const CELL: f32 = 52.0;
    const TOP: f32 = 40.0;
    let (wide, high) = (CELL * 11.0 + 24.0, TOP + CELL * 4.0 + 46.0);
    let (w, h) = ((wide * scale) as usize, (high * scale) as usize);
    let mut cv = Canvas::new(w, h, scale);
    cv.round([0.0, 0.0, wide, high], 20.0, 20.0, [DEEP[0], DEEP[1], DEEP[2]], DEEP[3], None);
    let live = spoken.now == Now::Listening;
    cv.round([12.0, 9.0, wide - 24.0, TOP - 8.0], 10.0, 10.0, if live { RED } else { CYAN }, if live { 60 } else { 26 }, None);
    let (word, colour) = match spoken.now {
        Now::Listening => ("Listening", RED),
        Now::Thinking => ("Writing", AMBER),
        Now::Idle => ("R1 held: say it", CYAN),
    };
    cv.round([22.0, 21.0, 9.0, 9.0], 4.5, 4.5, colour, 255, (spoken.now == Now::Idle).then_some(1.5));
    let from = cv.text(&fonts.bold, 40.0, 31.0, word, 15.0, colour) + 14.0;
    let back = if spoken.back && spoken.now == Now::Idle { "L2: take it back" } else { "" };
    let end = wide - 22.0 - width(&fonts.text, back, 14.0);
    cv.text(&fonts.text, end, 31.0, back, 14.0, SOFT);
    cv.text(&fonts.text, from, 31.0, &tail(&fonts.text, &spoken.line, 15.0, end - from - 10.0), 15.0, WHITE);
    for (row, keys) in crate::osk::ROWS.iter().enumerate() {
        for (col, c) in keys.chars().enumerate() {
            let (x, y) = (12.0 + CELL * col as f32, TOP + 8.0 + CELL * row as f32);
            let on = (col, row) == marked;
            cv.round([x + 2.0, y + 2.0, CELL - 4.0, CELL - 4.0], 12.0, 12.0, CYAN, if on { 170 } else { 40 }, None);
            let name = match c {
                '<' => "DEL".to_owned(),
                '_' => "SPC".to_owned(),
                '^' => "ENT".to_owned(),
                '!' => "X".to_owned(),
                c => c.to_uppercase().to_string(),
            };
            cv.text(&fonts.key, x + 26.0 - width(&fonts.key, &name, 19.0) / 2.0, y + 33.0, &name, 19.0, WHITE);
        }
    }
    cv.text(&fonts.word, 14.0, high - 12.0, "move: pad / right stick   type: cross or pad   square: delete   triangle: space   options: enter   X or circle: close", 15.0, SOFT);
    cv.pic
}
