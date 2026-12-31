//! The tiles above the HUD, moving: how each opens, calls for you and goes again. They are a picture of their own
//! above the strip, so that the rest of the HUD is not drawn anew for every step of a movement.

use super::*;

/// The ways to move, by the name in the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Style {
    /// Opens from a line of light; a ring draws itself round what is ready, then it breathes.
    #[default]
    Unfold,
    /// Springs up; arrows run at it from both sides; goes like a ship into a jump.
    Jump,
    /// Written line by line; brackets close on it like on a target.
    LockOn,
    /// There and gone, with a steady ring.
    Still,
}

pub const STYLES: [(&str, Style); 4] = [("unfold", Style::Unfold), ("jump", Style::Jump), ("lock-on", Style::LockOn), ("still", Style::Still)];

impl Style {
    pub fn named(name: &str) -> Style {
        STYLES.iter().find(|s| s.0 == name).map_or(Style::Unfold, |s| s.1)
    }
}

/// How far something is, told by the tile's own words.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Far {
    /// A share, 0 to 1.
    Part(f32),
    /// Seconds left.
    Left(f32),
    /// What a hit left and what there was before, 0 to 1: it drops at once, what was lost stays pale for a moment.
    Rest(f32, f32),
}

/// One tile: its words drawn once, then moved about.
#[derive(Clone, PartialEq)]
pub struct Tile {
    /// The same thing said in other words is the same tile.
    key: u32,
    words: Picture,
    /// Leaning ends, by this many pixels, instead of round ones.
    slant: Option<f32>,
    /// The one large button under a missile.
    large: bool,
    accent: [u8; 3],
    /// Wants you to press now, in this colour.
    call: Option<[u8; 3]>,
    far: Option<Far>,
    line: usize,
}

/// The check list's own number, beside those of `key`.
const LIST: u32 = 1 << 31 | 5;
/// The bars of a hit, one after another, and the word above the large button.
const BARS: u32 = 1 << 31 | 16;
const DANGER: u32 = 1 << 31 | 6;
/// The large button's middle to its edge, and how wide a bar is.
const LARGE: f32 = 76.0;
const BAR: f32 = 250.0;

/// Spooling and calibrating are the two halves of one bar.
fn far(label: &str) -> Option<Far> {
    let share = |s: &str| s.trim_end_matches('%').parse::<f32>().ok().map(|v| v / 200.0);
    // The ground: full when you are down.
    if let Some(v) = label.strip_prefix("Ground ").and_then(|s| s.split(' ').next()?.parse::<f32>().ok()) {
        return Some(Far::Part((1.0 - v / crate::landing::NEAR).clamp(0.0, 1.0)));
    }
    if let Some(v) = label.strip_prefix("Spooling ") {
        return share(v).map(Far::Part);
    }
    if let Some(v) = label.strip_prefix("Calibrating ") {
        return share(v).map(|v| Far::Part(0.5 + v));
    }
    let (m, s) = label.strip_prefix("Arriving in ")?.split_whitespace().next()?.split_once(':')?;
    Some(Far::Left(m.parse::<f32>().ok()? * 60.0 + s.parse::<f32>().ok()?))
}

fn key(one: &Pill) -> u32 {
    let word = one.parts[0].label.split(' ').next().unwrap_or("");
    match word {
        _ if one.buttons != 0 => one.buttons,
        "Spooling" | "Calibrating" => 1 << 31,
        "Arriving" | "Travelling" => 1 << 31 | 1,
        "Ground" => 1 << 31 | 3,
        "Contract:" => 1 << 31 | 4,
        _ => 1 << 31 | 2,
    }
}

/// The tiles that are up in a panel, drawn in the look of the design, `scale` pixels to a unit.
pub fn tiles(fonts: &Fonts, p: &Panel, scale: f32) -> Vec<Tile> {
    let mut all = if p.alarm { alarm(fonts, p, scale) } else { alerts(fonts, p, scale) };
    let line = all.iter().map(|t| t.line + 1).max().unwrap_or(0);
    for (n, (name, v, was)) in p.bars.iter().enumerate() {
        // Shields in the ship's colour, a hull or a body in that of a warning once it is low.
        let accent = match (*name, *v) {
            (_, v) if v < 25 => RED,
            ("Shields", _) => fonts.maker.map_or(CYAN, |m| m.colour),
            (_, v) if v < 60 => AMBER,
            _ => WHITE,
        };
        let mut cv = Canvas::new((BAR * scale).ceil() as usize, (HIGH * scale).round() as usize, scale);
        let mid = HIGH / 2.0;
        ring::picture_at(fonts, &mut cv, match *name { "Shields" => "shield", "Hull" => "hull", _ => "med" }, (26.0, mid), 20.0, WHITE);
        cv.text(&fonts.bold, 44.0, mid + 6.0, name, 17.0, WHITE);
        let much = format!("{v}%");
        cv.text(&fonts.bold, BAR - 20.0 - width(&fonts.bold, &much, 19.0), mid + 6.8, &much, 19.0, WHITE);
        let key = BARS + ["Shields", "Hull", "Health"].iter().position(|b| b == name).unwrap_or(3) as u32;
        all.push(Tile { key, words: cv.pic, slant: None, large: false, accent, call: None, far: Some(Far::Rest(f32::from(*v) / 100.0, f32::from(*was) / 100.0)), line: line + n });
    }
    if let Some(steps) = &p.steps {
        let accent = fonts.maker.map_or_else(|| fonts.look.accent(p.accent), |m| m.colour);
        let wide = list(None, fonts, steps, accent);
        let mut cv = Canvas::new((wide * scale).ceil() as usize, (HIGH * scale).round() as usize, scale);
        list(Some(&mut cv), fonts, steps, accent);
        // Above whatever else is up.
        let line = all.iter().map(|t| t.line + 1).max().unwrap_or(0);
        let slant = (fonts.design == Design::Rails).then_some(rails::ALERT * 0.28 * scale);
        all.push(Tile { key: LIST, words: cv.pic, slant, large: false, accent, call: None, far: None, line });
    }
    all
}

/// Under a missile: the countermeasures' button, large, with what is left of them, and the word above it.
fn alarm(fonts: &Fonts, p: &Panel, scale: f32) -> Vec<Tile> {
    let call = p.glow.map(|g| g.1).or(Some(RED));
    let side = (2.0 * LARGE * scale).round() as usize;
    let mut all: Vec<Tile> = pills(&p.pops).iter().map(|one| {
        let mut cv = Canvas::new(side, side, scale);
        let middle = |cv: &mut Canvas, f: &Font, base: f32, text: &str, size: f32, c: [u8; 3]| {
            let (text, size) = compact::fit(f, text, size, 11.0, 2.0 * LARGE - 26.0);
            cv.text(f, LARGE - width(f, &text, size) / 2.0, base, &text, size, c);
        };
        let wide = marks_width(fonts, one.buttons);
        marks(&mut cv, fonts, LARGE - wide / 2.0, 34.0, one.buttons, one.either);
        for (n, part) in one.parts.iter().take(2).enumerate() {
            let (word, left) = part.label.split_once(": ").unwrap_or((&part.label, ""));
            if n == 0 {
                middle(&mut cv, &fonts.bold, 74.0, word, 23.0, WHITE);
                middle(&mut cv, &fonts.bold, 104.0, left, 28.0, if left == "0" { RED } else { WHITE });
            } else {
                // The other one's way of pressing is part of what it says.
                let how = match part.how { "2x" => "2\u{d7} ", "" => "", how => &format!("{how} ") };
                middle(&mut cv, &fonts.text, 126.0, &format!("{how}{} {left}", word.to_lowercase()), 13.0, SOFT);
            }
        }
        Tile { key: key(one), words: cv.pic, slant: None, large: true, accent: RED, call, far: None, line: 0 }
    }).collect();
    let word = Pill { buttons: 0, either: false, parts: vec![Part { how: "", label: "Missile incoming".to_owned(), mark: None }], known: false };
    let mut cv = Canvas::new((pill_width(fonts, &word, 0) * scale).ceil() as usize, (HIGH * scale).round() as usize, scale);
    pill_words(&mut cv, fonts, &word, 0, 0.0, 0.0, RED, None);
    all.push(Tile { key: DANGER, words: cv.pic, slant: None, large: false, accent: RED, call, far: None, line: 1 });
    all
}

/// The check list in one row: what it is for, then every line with its tick; the next one bright, with its button.
/// Gives its width; without a canvas it only measures.
fn list(mut cv: Option<&mut Canvas>, fonts: &Fonts, steps: &crate::hud::Steps, accent: [u8; 3]) -> f32 {
    let mid = HIGH / 2.0;
    let say = |cv: &mut Option<&mut Canvas>, f: &Font, x: f32, text: &str, size: f32, c: [u8; 3]| match cv {
        Some(cv) => cv.text(f, x, mid + size * 0.35, text, size, c),
        None => x + width(f, text, size),
    };
    let mut x = say(&mut cv, &fonts.bold, 18.0, &steps.title.to_uppercase(), 14.0, accent) + 16.0;
    let next = steps.items.iter().position(|i| !i.1);
    for (n, (word, done)) in steps.items.iter().enumerate() {
        let now = next == Some(n);
        let r = if now { 7.0 } else { 6.0 };
        if let Some(cv) = cv.as_deref_mut() {
            let (cx, ring) = (x + 7.0, [x + 7.0 - r, mid - r, r * 2.0, r * 2.0]);
            if *done {
                cv.round(ring, r, r, DONE, 230, None);
                cv.line((cx - 3.0, mid + 0.3), (cx - 0.8, mid + 2.6), 1.8, INK);
                cv.line((cx - 0.8, mid + 2.6), (cx + 3.4, mid - 2.4), 1.8, INK);
            } else {
                cv.round(ring, r, r, if now { WHITE } else { SOFT }, if now { 255 } else { 150 }, Some(if now { 2.2 } else { 1.5 }));
            }
        }
        x += 20.0;
        let (font, size, c) = if now { (&fonts.bold, 17.0, WHITE) } else { (&fonts.text, 15.0, if *done { SOFT } else { ALT }) };
        x = say(&mut cv, font, x, word, size, c);
        if let Some((set, how)) = steps.by.as_ref().filter(|_| now) {
            x += 9.0;
            if let Some(cv) = cv.as_deref_mut() {
                marks(cv, fonts, x, mid, *set, false);
            }
            x += marks_width(fonts, *set);
            let word = match how.as_str() { "x2" => "twice", h => h };
            if !word.is_empty() {
                x = say(&mut cv, &fonts.text, x + 6.0, word, 14.0, ALT);
            }
        }
        x += 16.0;
    }
    x + 4.0
}

fn alerts(fonts: &Fonts, p: &Panel, scale: f32) -> Vec<Tile> {
    let modern = fonts.design != Design::Strip && compact::fits(p);
    let accent = fonts.maker.filter(|_| modern && p.tone != crate::hud::Tone::Alert).map_or_else(|| fonts.look.accent(p.accent), |m| m.colour);
    let canvas = |wide: f32, high: f32| {
        let (w, h) = ((wide * scale).ceil() as usize, (high * scale).round() as usize);
        Canvas::new(w, h, scale)
    };
    let call = |one: &Pill| p.glow.filter(|g| one.buttons != 0 && g.0 & one.buttons == one.buttons).map(|g| g.1);
    if modern && fonts.design == Design::Rails {
        return rails::alerts(fonts, p, rails::ROOM).into_iter().enumerate().flat_map(|(line, all)| all.into_iter().map(move |(one, wide)| (line, one, wide))).map(|(line, one, wide)| {
            let mut cv = canvas(wide, rails::ALERT);
            rails::alert_words(&mut cv, fonts, p, &one, 0.0, rails::ALERT / 2.0, if call(&one).is_some() { WHITE } else { accent });
            Tile { key: key(&one), words: cv.pic, slant: Some(rails::ALERT * 0.28 * scale), large: false, accent, call: call(&one), far: far(&one.parts[0].label), line }
        }).collect();
    }
    pills(&p.pops).iter().map(|one| {
        let mut cv = canvas(pill_width(fonts, one, 0), HIGH);
        pill_words(&mut cv, fonts, one, 0, 0.0, 0.0, accent, None);
        Tile { key: key(one), words: cv.pic, slant: None, large: false, accent, call: call(one), far: far(&one.parts[0].label), line: 0 }
    }).collect()
}

/// A tick.
const DONE: [u8; 3] = [92, 235, 130];
const IN: f64 = 0.36;
const OUT: f64 = 0.24;
/// How long the next one waits for the one that goes in its place.
const WAIT: f64 = 0.15;
/// A tile that only follows a press must not play about.
const PRESS_IN: f64 = 0.08;
const PRESS_OUT: f64 = 0.12;
/// Room round the tiles for the light and the brackets, in units.
pub const MARGIN: f32 = 26.0;
/// How far the light reaches.
const HALO: f32 = 17.0;

struct Actor {
    tile: Tile,
    /// Its middle from the row's middle and its width, on their way to where they belong.
    x: f32,
    wide: f32,
    to: f32,
    /// How far above the lowest line it stands, in pixels, on its way to its own.
    rise: f32,
    born: f64,
    called: Option<f64>,
    gone: Option<f64>,
    /// The bar as it is shown, and the most seconds a journey had left.
    fill: f32,
    longest: f32,
    /// It went because you pressed it.
    pressed: bool,
    /// When a hit took something off it, or the large button's count last changed.
    struck: Option<f64>,
    /// How far the pale strip of what was lost still reaches.
    ghost: f32,
}

/// What was lost stays for so long, then drains.
const LINGER: f64 = 0.5;

impl Actor {
    fn target(&self, pull: f32) -> Option<f32> {
        match self.tile.far {
            Some(Far::Part(v) | Far::Rest(v, _)) => Some(v),
            Some(Far::Left(s)) => Some(1.0 - s / self.longest.max(1.0)),
            None if self.tile.call.is_some() && self.tile.key == buttons::bit("r2") => Some(pull),
            None => None,
        }
    }

    /// Follows a finger and does not call.
    fn plain(&self) -> bool {
        self.tile.call.is_none() && self.called.is_none() && self.tile.key & 1 << 31 == 0
    }
}

/// What a tile looks like at one moment.
struct Pose {
    open: f32,
    tall: f32,
    dy: f32,
    alpha: f32,
    words: f32,
    stretch: f32,
    halo: f32,
    ring: f32,
    ring_alpha: f32,
    sweep: Option<f32>,
    flash: f32,
    /// How far down it is written, and the torn lines' reach in pixels while it is.
    scan: f32,
    torn: f32,
    /// The brackets' distance in units and how bright they are.
    brackets: Option<(f32, f32)>,
    /// How far the arrows have run, 0 to 1.
    arrows: Option<f32>,
}

fn smooth(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0) as f32;
    t * t * (3.0 - 2.0 * t)
}

/// Quick at first, then settling.
fn out(t: f64) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0) as f32).powi(3)
}

/// The tiles that are up and how each stands.
#[derive(Default)]
pub struct Stage {
    pub style: Style,
    /// Pixels to a unit.
    pub scale: f32,
    actors: Vec<Actor>,
    pull: f32,
    pulled_at: f64,
    last: f64,
    size: (usize, usize),
    /// How far up each line starts, in pixels.
    floors: Vec<f32>,
}

/// A line is as high as the highest tile in it; with nothing up the last ones stay, for what is on its way out.
fn floors(tiles: &[Tile], scale: f32, was: &[f32]) -> Vec<f32> {
    let Some(most) = tiles.iter().map(|t| t.line).max() else { return was.to_vec() };
    let mut at = 0.0;
    (0..=most).map(|line| {
        let here = at;
        at += tiles.iter().filter(|t| t.line == line).map(|t| t.words.h as f32).fold(0.0, f32::max) + 8.0 * scale;
        here
    }).collect()
}

fn rise(floors: &[f32], line: usize) -> f32 {
    floors.get(line).or(floors.last()).copied().unwrap_or(0.0)
}

impl Stage {
    pub fn new(style: Style, scale: f32) -> Stage {
        Stage { style, scale, ..Stage::default() }
    }

    /// The tiles that are to be up from now on.
    pub fn set(&mut self, t: f64, tiles: Vec<Tile>) {
        let gap = GAP * 1.6 * self.scale;
        for a in &mut self.actors {
            if a.gone.is_none() && !tiles.iter().any(|new| new.key == a.tile.key) {
                a.gone = Some(t);
                a.pressed = a.tile.call.is_some() && a.tile.key == buttons::bit("r2") && t - self.pulled_at < 1.5;
            }
        }
        // A line is as high as the highest in it.
        self.floors = floors(&tiles, self.scale, &self.floors);
        let widths = |line: usize| tiles.iter().filter(move |o| o.line == line).map(|o| o.words.w as f32);
        let mut at: Vec<f32> = (0..=tiles.iter().map(|o| o.line).max().unwrap_or(0)).map(|l| -(widths(l).sum::<f32>() + gap * widths(l).count().saturating_sub(1) as f32) / 2.0).collect();
        for tile in tiles {
            let wide = tile.words.w as f32;
            let to = at[tile.line] + wide / 2.0;
            at[tile.line] += wide + gap;
            let left = if let Some(Far::Left(s)) = tile.far { s } else { 0.0 };
            match self.actors.iter_mut().find(|a| a.gone.is_none() && a.tile.key == tile.key) {
                Some(a) => {
                    a.called = tile.call.and(a.called.or(Some(t)));
                    a.longest = a.longest.max(left);
                    if tile.large && tile.words != a.tile.words || matches!((tile.far, a.tile.far), (Some(Far::Rest(new, _)), Some(Far::Rest(old, _))) if new < old) {
                        a.struck = Some(t);
                    }
                    (a.tile, a.to) = (tile, to);
                }
                None => {
                    // Where another is just going it waits for the room.
                    let crowded = self.style != Style::Still && self.actors.iter().any(|a| a.gone == Some(t) && !a.plain() && a.tile.line == tile.line && (a.x - to).abs() < (a.wide + wide) / 2.0);
                    let after_flash = if self.actors.iter().any(|a| a.gone == Some(t) && a.pressed) { 0.12 } else { 0.0 };
                    let born = if crowded { t + WAIT + after_flash } else { t };
                    let called = tile.call.map(|_| born);
                    let (ghost, struck) = if let Some(Far::Rest(_, was)) = tile.far { (was, Some(born)) } else { (0.0, None) };
                    self.actors.push(Actor { rise: rise(&self.floors, tile.line), tile, x: to, wide, to, born, called, gone: None, fill: ghost, longest: left, pressed: false, struck, ghost });
                }
            }
        }
    }

    /// How far R2 is down: what waits for it fills with it.
    pub fn pull(&mut self, t: f64, pull: f32) {
        self.pull = pull;
        if pull > 0.8 {
            self.pulled_at = t;
        }
    }

    /// Whether R2 fills something now.
    pub fn wants_pull(&self) -> bool {
        self.actors.iter().any(|a| a.gone.is_none() && a.tile.call.is_some() && a.tile.key == buttons::bit("r2"))
    }

    /// Seconds until the next picture is due; `None` while nothing moves.
    pub fn due(&self, t: f64) -> Option<f64> {
        if self.actors.is_empty() {
            return None;
        }
        let quick = self.actors.iter().any(|a| {
            a.gone.is_some() || t - a.born < 1.2 || (a.x - a.to).abs() > 0.5 || (a.gone.is_none() && (a.rise - rise(&self.floors, a.tile.line)).abs() > 0.5) || a.struck.is_some_and(|s| t - s < LINGER + 1.2) || (a.wide - a.tile.words.w as f32).abs() > 0.5 || a.target(self.pull).is_some_and(|f| (f - a.fill).abs() > 0.004) || a.called.is_some_and(|c| t - c < 1.2)
        });
        if quick {
            return Some(0.025);
        }
        let calls = self.actors.iter().any(|a| a.tile.call.is_some());
        (self.style != Style::Still && (calls || self.actors.iter().any(|a| a.tile.far.is_some()))).then_some(0.04)
    }

    /// The picture for this moment, the tiles standing `MARGIN` above its bottom; `None` when nothing is up.
    pub fn frame(&mut self, t: f64) -> Option<Picture> {
        let dt = (t - self.last).clamp(0.0, 0.1) as f32;
        self.last = t;
        let style = self.style;
        let over = |a: &Actor| match (style, a.plain()) {
            (Style::Still, _) => 0.0,
            (_, true) => PRESS_OUT,
            _ => OUT + if a.pressed { 0.12 } else { 0.0 },
        };
        self.actors.retain(|a| a.gone.is_none_or(|g| t - g < over(a)));
        if self.actors.is_empty() {
            self.size = (0, 0);
            return None;
        }
        let glide = if style == Style::Still { 1.0 } else { 1.0 - (-dt * 14.0).exp() };
        let pull = self.pull;
        for a in &mut self.actors {
            a.x += (a.to - a.x) * glide;
            a.wide += (a.tile.words.w as f32 - a.wide) * glide;
            if a.gone.is_none() {
                a.rise += (rise(&self.floors, a.tile.line) - a.rise) * glide;
            }
            if let Some(f) = a.target(pull).filter(|_| a.gone.is_none()) {
                let hit = matches!(a.tile.far, Some(Far::Rest(..))) && f < a.fill;
                a.fill += (f - a.fill) * if style == Style::Still || hit { 1.0 } else { 1.0 - (-dt * 10.0).exp() };
            }
            // What was lost waits, then drains.
            a.ghost = if a.ghost <= a.fill { a.fill } else if a.struck.is_some_and(|s| t - s > LINGER) { (a.ghost + (a.fill - a.ghost) * (1.0 - (-dt * 6.0).exp()) - 0.05 * dt).max(a.fill) } else { a.ghost };
        }
        let s = self.scale;
        let margin = MARGIN * s;
        // Only ever wider while something is up: a window that changes size flickers.
        let step = 160.0 * s;
        let half = self.actors.iter().map(|a| a.x.abs().max(a.to.abs()) + a.tile.words.w as f32 / 2.0).fold(0.0, f32::max) + margin + 60.0 * s;
        let high = self.actors.iter().map(|a| a.rise.max(rise(&self.floors, a.tile.line)) + a.tile.words.h as f32).fold(0.0, f32::max) + 2.0 * margin;
        self.size = (self.size.0.max(((2.0 * half / step).ceil() * step) as usize), self.size.1.max(high as usize));
        let (w, h) = self.size;
        let mut cv = Canvas::new(w, h, s);
        // What goes lies under what comes.
        for going in [true, false] {
            for a in self.actors.iter().filter(|a| a.gone.is_some() == going) {
                let pose = pose(style, a, t);
                let cy = h as f32 - margin - a.rise - a.tile.words.h as f32 / 2.0;
                paint(&mut cv, a, &pose, w as f32 / 2.0 + a.x, cy, t);
            }
        }
        // Brackets and arrows are for all that call in a row together.
        for going in [true, false] {
            for line in 0..=self.actors.iter().map(|a| a.tile.line).max().unwrap_or(0) {
                let mut row = self.actors.iter().filter(|a| a.tile.line == line && a.gone.is_some() == going && a.called.is_some() && t >= a.born).peekable();
                let Some(&first) = row.peek() else { continue };
                let (l, r) = row.fold((f32::MAX, f32::MIN), |(l, r), a| (l.min(a.x - a.wide / 2.0), r.max(a.x + a.wide / 2.0)));
                let high = first.tile.words.h as f32;
                let cy = h as f32 - margin - first.rise - high / 2.0;
                round_all(&mut cv, &pose(style, first, t), [w as f32 / 2.0 + l, w as f32 / 2.0 + r, cy, high / 2.0], first.tile.call.unwrap_or(first.tile.accent));
            }
        }
        Some(cv.pic)
    }
}

/// How often it calls: danger quicker than an offer.
fn period(call: Option<[u8; 3]>) -> f64 {
    if call.is_some_and(|c| c[0] > c[1]) { 0.85 } else { 1.5 }
}

fn pose(style: Style, a: &Actor, t: f64) -> Pose {
    let still = Pose { open: 1.0, tall: 1.0, dy: 0.0, alpha: 1.0, words: 1.0, stretch: 1.0, halo: 0.0, ring: 1.0, ring_alpha: 0.0, sweep: None, flash: 0.0, scan: 1.0, torn: 0.0, brackets: None, arrows: None };
    let age = t - a.born;
    let mut p = still;
    if style == Style::Still {
        if a.tile.call.is_some() {
            (p.halo, p.ring_alpha) = (0.75, 1.0);
        }
        return p;
    }
    if a.tile.large {
        // It grows out of the HUD, breathes, and gives a little as you press it.
        let k = a.gone.map_or(out(age / 0.22), |g| 1.0 - smooth((t - g) / OUT));
        let on = (age / period(a.tile.call)).max(0.0);
        let beat = (0.5 - 0.5 * (on * std::f64::consts::TAU).cos()) as f32;
        let hit = a.struck.map_or(0.0, |s| 1.0 - smooth((t - s) / 0.2));
        let size = (0.42 + 0.58 * k) * (1.0 - 0.07 * hit);
        (p.open, p.tall, p.alpha, p.words) = (size, size, (k * 1.6).min(1.0), smooth(f64::from(k) * 2.0 - 1.0));
        (p.ring_alpha, p.halo, p.flash) = (0.6 + 0.4 * beat, 0.35 + 0.65 * beat, 0.7 * hit);
        return p;
    }
    if a.plain() {
        p.alpha = a.gone.map_or(smooth(age / PRESS_IN), |g| 1.0 - smooth((t - g) / PRESS_OUT));
        return p;
    }
    if let Some(since) = a.called.filter(|_| a.gone.is_none()) {
        let on = t - since.max(a.born + IN * 0.8);
        let period = period(a.tile.call);
        let beat = if on < 0.0 { 0.0 } else { (0.5 - 0.5 * (on / period * std::f64::consts::TAU).cos()) as f32 };
        let grown = smooth(on / 0.45);
        match style {
            Style::Unfold => {
                (p.ring, p.ring_alpha) = (out(on / 0.5), 0.6 + 0.4 * beat);
                p.halo = grown * (0.28 + 0.72 * beat);
                // Every other breath a light runs over it.
                let lap = on.rem_euclid(period * 2.0) / 0.8;
                p.sweep = (on > 0.0 && lap < 1.0).then_some(lap as f32);
            }
            Style::Jump => {
                let run = (on / period).rem_euclid(1.0);
                p.arrows = (on > 0.0).then_some(run as f32);
                // It lights up as the arrows get there.
                let hit = (1.0 - ((run + 0.25).rem_euclid(1.0) / 0.7).min(1.0)) as f32;
                (p.ring_alpha, p.halo) = (grown * (0.55 + 0.45 * hit), grown * (0.2 + 0.8 * hit));
            }
            _ => {
                (p.ring_alpha, p.halo) = (0.35 + 0.35 * beat, grown * (0.15 + 0.55 * beat));
                p.brackets = Some((4.0 + 26.0 * (1.0 - out(on / 0.35)) + 5.0 * (1.0 - beat), smooth(on / 0.15) * (0.65 + 0.35 * beat)));
            }
        }
    }
    if age < IN * 1.3 && a.gone.is_none() {
        let k = age / IN;
        match style {
            Style::Unfold => {
                (p.open, p.tall, p.words) = (0.04 + 0.96 * out(k / 0.6), 0.07 + 0.93 * smooth((k - 0.35) / 0.65), smooth((k - 0.6) / 0.6));
                p.flash = 0.8 * (1.0 - smooth(k / 0.8));
            }
            Style::Jump => {
                let k = k as f32;
                p.dy = 20.0 * (-5.0 * k).exp() * (7.0 * k).cos();
                p.alpha = smooth(f64::from(k) / 0.4);
            }
            _ => (p.scan, p.torn) = (smooth(k), 9.0 * (1.0 - smooth(k))),
        }
    }
    if let Some(g) = a.gone {
        let k = (t - g) / OUT;
        // You pressed it: one flash before it goes.
        let k = if a.pressed {
            p.flash = 0.9 * (1.0 - smooth(k / 0.8));
            (p.ring_alpha, p.halo) = (1.0 - smooth(k - 0.5), 1.0 - smooth(k - 0.4));
            k - 0.5
        } else {
            k
        };
        let left = 1.0 - smooth(k);
        match style {
            Style::Unfold => (p.words, p.tall, p.open) = (1.0 - smooth(k / 0.4), 0.07 + 0.93 * (1.0 - smooth(k / 0.6)), 1.0 - smooth((k - 0.45) / 0.55)),
            Style::Jump => (p.stretch, p.alpha, p.words) = (1.0 + if a.pressed { 2.2 } else { 0.3 } * smooth(k).powi(2), left, 1.0 - smooth(k / 0.7)),
            _ => {
                (p.scan, p.torn) = (left, 9.0 * (1.0 - left));
                p.brackets = a.called.map(|_| (4.0 + 26.0 * (1.0 - left), left));
            }
        }
    }
    p
}

/// One tile as `p` has it, its middle at `cx`, `cy`.
fn paint(cv: &mut Canvas, a: &Actor, p: &Pose, cx: f32, cy: f32, t: f64) {
    if t < a.born || p.alpha <= 0.0 || p.open <= 0.0 || p.scan <= 0.0 {
        return;
    }
    let s = cv.s;
    let cy = cy + p.dy * s;
    let tile = &a.tile;
    let (full, high) = (a.wide / 2.0, tile.words.h as f32 / 2.0);
    let (hw, hh) = (full * p.open * p.stretch, (high * p.tall).max(1.0));
    let colour = tile.call.unwrap_or(tile.accent);
    let reach = HALO * s;
    let bar = tile.far.is_some() || a.fill > 0.02;
    let bar_at = -hw + 2.0 * hw * a.fill.clamp(0.0, 1.0);
    let ghost_at = if matches!(tile.far, Some(Far::Rest(..))) { -hw + 2.0 * hw * a.ghost.clamp(0.0, 1.0) } else { f32::MIN };
    let band = p.sweep.map(|k| -hw * 1.3 + 2.6 * hw * k);
    // On a journey a light runs along the part that is done.
    let running = (matches!(tile.far, Some(Far::Part(_) | Far::Left(_))) && a.gone.is_none()).then(|| -hw + (bar_at + hw) * ((t / 1.6).rem_euclid(1.0) as f32));
    let ground = PILL.map(f32::from);
    let light = colour.map(f32::from);
    let lit = |c: [f32; 3], a: f32, over: ([f32; 3], f32)| -> ([f32; 3], f32) {
        // `c` at `a` over what is there.
        let whole = a + over.1 * (1.0 - a);
        if whole <= 0.0 { over } else { ([0, 1, 2].map(|i| (c[i] * a + over.0[i] * over.1 * (1.0 - a)) / whole), whole) }
    };
    let far = if p.halo > 0.0 { reach } else { 2.0 * s };
    let (x0, x1) = ((cx - hw - far).max(0.0) as i32, ((cx + hw + far).ceil() as i32).min(cv.pic.w as i32));
    let (y0, y1) = ((cy - hh - far).max(0.0) as i32, ((cy + hh + far).ceil() as i32).min(cv.pic.h as i32));
    let written = cy - high + 2.0 * high * p.scan;
    for y in y0..y1 {
        let fy = y as f32 + 0.5 - cy;
        if p.scan < 1.0 && y as f32 > written + 1.0 {
            break;
        }
        // Torn lines, each group of rows moved by its own amount.
        let tear = if p.torn > 0.0 {
            let n = ((y as f32 / (5.0 * s)) as u32).wrapping_mul(2_654_435_761).wrapping_add(((t * 25.0) as u32).wrapping_mul(40_503));
            ((n >> 13 & 255) as f32 / 127.5 - 1.0) * p.torn * s
        } else {
            0.0
        };
        let front = if p.scan < 1.0 { (1.0 - (written - y as f32).abs() / (3.0 * s)).max(0.0) } else { 0.0 };
        for x in x0..x1 {
            let fx = x as f32 + 0.5 - cx - tear;
            let d = match tile.slant {
                Some(slant) => {
                    let lean = slant * p.tall;
                    (fy.abs() - hh).max((fx.abs() - (hw - lean / 2.0 + lean / 2.0 * fy / hh)) * 0.96)
                }
                None => {
                    let r = hw.min(hh);
                    let (qx, qy) = (fx.abs() - (hw - r), fy.abs() - (hh - r));
                    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
                }
            };
            if d >= far {
                continue;
            }
            let mut c = ([0.0; 3], 0.0);
            let inside = (0.5 - d).clamp(0.0, 1.0);
            if d > 0.0 && p.halo > 0.0 {
                let k = 1.0 - d / reach;
                c = (light, k * k * 0.8 * p.halo);
            }
            if inside > 0.0 {
                let mut g = (ground, 0.84);
                if p.halo > 0.0 {
                    g = lit(light, 0.20 * p.halo, g);
                }
                if bar && fx < bar_at {
                    let edge = (1.0 - (bar_at - fx) / (26.0 * s)).max(0.0);
                    g = lit(light, 0.24 + 0.34 * edge * edge, g);
                    if let Some(run) = running {
                        let k = 1.0 - (fx - run).abs() / (34.0 * s);
                        if k > 0.0 {
                            g = lit([255.0; 3], 0.20 * k * k, g);
                        }
                    }
                }
                if fx >= bar_at && fx < ghost_at {
                    g = lit([232.0, 112.0, 92.0], 0.62, g);
                }
                if let Some(at) = band {
                    let k = 1.0 - (fx + fy * 0.5 - at).abs() / (30.0 * s);
                    if k > 0.0 {
                        g = lit([255.0; 3], 0.42 * k * k, g);
                    }
                }
                if p.words > 0.0 {
                    let (wx, wy) = ((fx / p.stretch + tile.words.w as f32 / 2.0) as i32, (fy + high) as i32);
                    if wx >= 0 && wy >= 0 && (wx as usize) < tile.words.w && (wy as usize) < tile.words.h {
                        let px = &tile.words.rgba[(wy as usize * tile.words.w + wx as usize) * 4..][..4];
                        if px[3] > 0 {
                            g = lit([f32::from(px[0]), f32::from(px[1]), f32::from(px[2])], f32::from(px[3]) / 255.0 * p.words, g);
                        }
                    }
                }
                if p.flash > 0.0 {
                    g = lit([235.0, 250.0, 255.0], p.flash, g);
                }
                if front > 0.0 {
                    g = lit([235.0, 250.0, 255.0], front * 0.9, g);
                }
                c = lit(g.0, g.1 * inside, c);
            }
            // The ring; while it is being drawn it runs from the middle below round both ends to the middle above.
            let thick = if p.ring_alpha > 0.0 { 1.5 * s } else { 0.6 * s };
            let on = (thick - d.abs() + 0.5).clamp(0.0, 1.0);
            // Leaning tiles have only their two ends drawn until they call.
            let on = if tile.slant.is_some() && p.ring_alpha <= 0.0 && fy.abs() > hh - 1.5 * s && fx.abs() < hw - tile.slant.unwrap_or(0.0) { 0.0 } else { on };
            if on > 0.0 {
                let around = if fy > 0.0 { fx.abs() / hw * 0.5 } else { 1.0 - fx.abs() / hw * 0.5 };
                if p.ring_alpha > 0.0 && around <= p.ring {
                    let head = if p.ring < 1.0 { (1.0 - (p.ring - around) * 8.0).max(0.0) } else { 0.0 };
                    let bright = [0, 1, 2].map(|i| light[i] + (255.0 - light[i]) * head);
                    c = lit(bright, on * p.ring_alpha.min(1.0), c);
                } else {
                    c = lit(tile.accent.map(f32::from), on * 0.45, c);
                }
            }
            let shade = if a.gone.is_some() || p.alpha < 1.0 { p.alpha } else { 1.0 };
            cv.blend(x, y, c.0.map(|v| v as u8), (c.1 * shade * 255.0) as u8);
        }
    }
}

/// The brackets or the arrows of a row, from `l` to `r` in pixels.
fn round_all(cv: &mut Canvas, p: &Pose, [l, r, cy, high]: [f32; 4], colour: [u8; 3]) {
    let s = cv.s;
    if let Some((out, bright)) = p.brackets.filter(|b| b.1 > 0.02) {
        let (l, r, u, b) = (l / s - out, r / s + out, (cy - high) / s - out, (cy + high) / s + out);
        for (x, y, dx, dy) in [(l, u, 1.0, 1.0), (r, u, -1.0, 1.0), (l, b, 1.0, -1.0), (r, b, -1.0, -1.0)] {
            faint(cv, (x, y), (x + dx * 15.0, y), 2.8, colour, bright);
            faint(cv, (x, y), (x, y + dy * 11.0), 2.8, colour, bright);
        }
    }
    if let Some(run) = p.arrows {
        for side in [-1.0f32, 1.0] {
            for n in 0..3 {
                // The outer one lights first.
                let k = (run * 1.35 - n as f32 * 0.22).clamp(0.0, 1.0);
                let bright = 0.18 + 0.82 * (k * std::f32::consts::PI).sin().max(0.0);
                let x = if side < 0.0 { l } else { r } / s + side * (38.0 - n as f32 * 12.0 - 3.0 * k);
                let y = cy / s;
                for up in [-1.0, 1.0] {
                    faint(cv, (x + side * 5.0, y + up * 8.0), (x - side * 2.0, y), 3.0, colour, bright);
                }
            }
        }
    }
}

/// A line that may be see-through.
fn faint(cv: &mut Canvas, a: (f32, f32), b: (f32, f32), thick: f32, c: [u8; 3], alpha: f32) {
    let s = cv.s;
    let (a, b, half) = ((a.0 * s, a.1 * s), (b.0 * s, b.1 * s), (thick * s / 2.0).max(0.6));
    cv.shape(a.0.min(b.0) - half, a.1.min(b.1) - half, a.0.max(b.0) + half, a.1.max(b.1) + half, c, (alpha.clamp(0.0, 1.0) * 255.0) as u8, move |x, y| to_line((x, y), a, b) - half);
}

/// How far above the strip's bottom the tiles' picture ends, for them to stand just clear of the strip.
pub fn lift(strip: &Picture, scale: f32) -> i32 {
    taken(strip, (300.0 * scale) as usize) as i32 + ((10.0 - MARGIN) * scale) as i32
}

/// How much of a HUD in one piece stands below the live boxes, which are farther apart than the tiles.
pub fn clear(strip: &Picture, scale: f32) -> i32 {
    taken(strip, (540.0 * scale) as usize) as i32
}

/// The same with nothing below them: in the HUD's own place.
pub fn low(scale: f32) -> i32 {
    ((6.0 - MARGIN) * scale) as i32
}

/// How far up from its bottom a picture is taken, within `half` pixels of its middle.
fn taken(p: &Picture, half: usize) -> usize {
    let (from, to) = (p.w / 2 - half.min(p.w / 2), (p.w / 2 + half).min(p.w));
    (0..p.h).find(|y| p.rgba[(y * p.w + from) * 4..(y * p.w + to) * 4].chunks(4).any(|px| px[3] > 90)).map_or(0, |y| p.h - y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(pops: Vec<Chip>, glow: Option<(u32, [u8; 3])>) -> Panel {
        let m = crate::map::Mapper::new(crate::map::read(crate::map::OWN).unwrap());
        Panel { pops, glow, ..crate::hud::Hud::default().step(0.0, 0, &m, true, false) }
    }

    /// A whole jump in every style and design: something to see all the while, and nothing left afterwards.
    #[test]
    fn a_jump_plays_from_start_to_end_and_leaves_nothing() {
        let mut fonts = Fonts::load().unwrap();
        for (name, style) in STYLES {
            for (_, design) in DESIGNS {
                fonts.design = design;
                let mut stage = Stage::new(style, 0.5);
                let (mut seen, mut t) = (0, 0.0);
                while let Some((pops, glow, pull)) = scene(t) {
                    let up = !pops.is_empty();
                    stage.pull(t, pull);
                    stage.set(t, tiles(&fonts, &panel(pops, glow), 0.5));
                    let frame = stage.frame(t);
                    assert!(!up || frame.is_some(), "{name} at {t}");
                    if let Some(p) = frame {
                        assert_eq!(p.rgba.len(), p.w * p.h * 4);
                        seen += usize::from(p.rgba.chunks(4).any(|px| px[3] > 150));
                    }
                    t += 0.05;
                }
                assert!(seen > 200, "{name} {design:?}: {seen}");
                assert!(stage.frame(t).is_none() && stage.due(t).is_none(), "{name}");
            }
        }
    }

    #[test]
    fn it_keeps_calling_until_you_go_and_still_does_not_move() {
        let fonts = Fonts::load().unwrap();
        let r2 = buttons::bit("r2");
        let ready = || tiles(&fonts, &panel(vec![Chip::new(r2, "hold", "Quantum travel")], Some((r2, [80, 240, 140]))), 0.5);
        for (name, style) in STYLES {
            let mut stage = Stage::new(style, 0.5);
            stage.set(0.0, ready());
            // A minute later, over one breath.
            let light: Vec<u64> = (0..30).map(|n| stage.frame(60.0 + f64::from(n) * 0.05).unwrap().rgba.iter().map(|v| u64::from(*v)).sum()).collect();
            let (low, high) = (light.iter().min().unwrap(), light.iter().max().unwrap());
            assert_eq!(high > &(low * 105 / 100), style != Style::Still, "{name}: {low} {high}");
            assert_eq!(stage.due(61.0).is_some(), style != Style::Still);
        }
    }

    #[test]
    fn under_a_missile_one_large_button_and_what_a_hit_took_drains() {
        let fonts = Fonts::load().unwrap();
        let square = buttons::bit("square");
        let missile = |decoys: u32, bars| Panel { alarm: true, bars, ..panel(vec![Chip::new(square, "", &format!("decoy: {decoys}")), Chip::new(square, "hold", "noise: 4")], Some((square, RED))) };
        let mut stage = Stage::new(Style::Unfold, 1.0);
        stage.set(0.0, tiles(&fonts, &missile(24, vec![]), 1.0));
        assert_eq!(stage.actors.len(), 2, "the button and the word");
        let large = &stage.actors[0].tile;
        assert!(large.large && large.words.w == large.words.h && large.words.w > 3 * HIGH as usize);
        for n in 0..20 {
            stage.frame(f64::from(n) * 0.05);
        }
        // The word stands clear above it.
        assert!(stage.actors[1].rise >= stage.actors[0].tile.words.h as f32);
        stage.set(1.0, tiles(&fonts, &missile(23, vec![("Shields", 62, 100)]), 1.0));
        assert_eq!((stage.actors.len(), stage.actors[0].struck), (3, Some(1.0)));
        stage.frame(1.1);
        let bar = |s: &Stage| (s.actors[2].fill, s.actors[2].ghost);
        assert_eq!(bar(&stage), (0.62, 1.0));
        for n in 0..60 {
            stage.frame(1.1 + f64::from(n) * 0.03);
        }
        assert_eq!(bar(&stage), (0.62, 0.62));
        stage.set(4.0, vec![]);
        assert!(stage.frame(4.5).is_none() && stage.due(4.5).is_none());
    }

    #[test]
    fn the_same_tile_with_other_words_does_not_open_anew() {
        let fonts = Fonts::load().unwrap();
        let line = |s: &str| tiles(&fonts, &panel(vec![Chip::new(0, "", s)], None), 1.0);
        let mut stage = Stage::new(Style::Unfold, 1.0);
        stage.set(0.0, line("Spooling 10%"));
        stage.set(1.0, line("Calibrating 40%"));
        assert_eq!((stage.actors.len(), stage.actors[0].born, stage.actors[0].target(0.0)), (1, 0.0, Some(0.7)));
        stage.set(2.0, line("Arriving in 1:05  4.2 Gm  Hurston"));
        assert_eq!(stage.actors.len(), 2, "the one goes, the other comes");
        stage.frame(3.0);
        stage.set(20.0, line("Arriving in 0:13  0.8 Gm  Hurston"));
        assert_eq!(stage.actors[0].target(0.0), Some(0.8));
    }
}

/// A jump from start to end, for trying the movements: what is up at `t`, and how far R2 is pulled.
pub fn scene(t: f64) -> Option<(Vec<Chip>, Option<(u32, [u8; 3])>, f32)> {
    let r2 = buttons::bit("r2");
    let tile = |buttons, how: &str, label: String| vec![Chip::new(buttons, how, &label)];
    let tens = |k: f64| ((k * 10.0) as u32 * 10).max(10);
    Some(match t {
        t if t < 1.6 => (tile(0, "", format!("Spooling {}%", tens(t / 1.6))), None, 0.0),
        t if t < 3.0 => (tile(0, "", format!("Calibrating {}%", tens((t - 1.6) / 1.4))), None, 0.0),
        t if t < 7.6 => (tile(r2, "hold", "Quantum travel".to_owned()), Some((r2, [80, 240, 140])), smooth((t - 6.9) / 0.6)),
        t if t < 12.0 => {
            let left = 12.0 - t;
            (tile(0, "", format!("Arriving in 0:{:02}  {:.1} Gm  Hurston", left.ceil() as u32, left * 1.7)), None, 0.0)
        }
        t if t < 13.0 => (Vec::new(), None, 0.0),
        _ => return None,
    })
}
