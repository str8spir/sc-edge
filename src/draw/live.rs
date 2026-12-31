//! What your craft is doing now, in boxes of their own that move by themselves: shields, hull and both tanks as
//! something liquid, the height with a rolling scale, the ground coming up as you land, and the call to pull up.

use super::liquid::{hue, pour, towards, Shape, Vessel, Wave, HYDROGEN, QUANTUM};
use super::*;
use crate::landing::Touch;
use crate::ship::Category;
use std::f32::consts::TAU;

const GREEN: [u8; 3] = [70, 230, 130];
const GROUND: u8 = 176;

/// What is told about the craft; every level 0 to 1, `None` where the game says nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Craft {
    pub kind: Option<Category>,
    pub hull: Option<f32>,
    /// Front, back, left, right; or front, back; or one all round. Empty for a craft without shields.
    pub faces: Vec<f32>,
    pub off: bool,
    pub hydrogen: Option<f32>,
    pub quantum: Option<f32>,
    /// Minutes left in each tank at the rate of late.
    pub minutes: [Option<u16>; 2],
    /// Systems in trouble, and whether it is bad.
    pub lamps: Vec<(&'static str, bool)>,
    /// The tanks are shown elsewhere.
    pub no_tanks: bool,
    /// Each tank has a mark where it will stand in a minute.
    pub soon: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    /// Metres, over what is below you or over the sea.
    pub height: f32,
    pub sea: bool,
    /// Metres a second upwards.
    pub climb: f32,
    pub landing: bool,
    pub gear_up: bool,
}

/// How it is drawn: the same finish and colours as the rest of the HUD.
#[derive(Clone)]
pub struct Look {
    pub fonts: Fonts,
    pub accent: [u8; 3],
    pub finish: change::Finish,
    pub scale: f32,
}

impl Look {
    pub(super) fn maker(&self) -> Maker {
        self.fonts.maker.unwrap_or(Maker { colour: self.accent, cut: (6.0, 6.0), round: 0.0, code: "" })
    }
}

/// The sizes of the three boxes, in units.
pub const CRAFT: (f32, f32) = (268.0, 200.0);
pub const HEIGHT: (f32, f32) = (176.0, 200.0);
pub const CALL: (f32, f32) = (540.0, 132.0);

const AT: (f32, f32) = (CRAFT.0 / 2.0, 90.0);
const WEDGE: (f32, f32) = (47.0, 65.0);
const TUBE: [[f32; 4]; 2] = [[20.0, 34.0, 18.0, 112.0], [CRAFT.0 - 38.0, 34.0, 18.0, 112.0]];

/// A craft seen from above, by its kind: half of it from nose to tail, in units about its middle.
pub(super) fn outline(kind: Option<Category>) -> Vec<(f32, f32)> {
    use Category::*;
    let half: &[(f32, f32)] = match kind {
        Some(Hauler | Industrial) => &[(0.0, -36.0), (9.0, -31.0), (12.0, -16.0), (17.0, -10.0), (18.0, 6.0), (30.0, 12.0), (30.0, 24.0), (17.0, 26.0), (14.0, 35.0), (0.0, 33.0)],
        Some(Capital) => &[(0.0, -39.0), (7.0, -30.0), (9.0, -6.0), (17.0, 2.0), (19.0, 20.0), (13.0, 24.0), (12.0, 37.0), (0.0, 35.0)],
        Some(Gunship | HeavyFighter) => &[(0.0, -35.0), (7.0, -24.0), (9.0, -10.0), (22.0, -6.0), (33.0, 8.0), (33.0, 19.0), (16.0, 20.0), (13.0, 33.0), (0.0, 28.0)],
        Some(Rover | Armour | Exosuit) => &[(0.0, -30.0), (12.0, -30.0), (16.0, -24.0), (22.0, -22.0), (22.0, -9.0), (17.0, -7.0), (17.0, 9.0), (22.0, 11.0), (22.0, 25.0), (16.0, 27.0), (12.0, 31.0), (0.0, 31.0)],
        Some(Hover) => &[(0.0, -36.0), (6.0, -24.0), (7.0, -4.0), (12.0, 6.0), (11.0, 26.0), (6.0, 34.0), (0.0, 31.0)],
        _ => &[(0.0, -37.0), (5.0, -25.0), (7.0, -9.0), (15.0, 1.0), (33.0, 15.0), (32.0, 21.0), (15.0, 20.0), (11.0, 31.0), (0.0, 26.0)],
    };
    half.iter().copied().chain(half.iter().rev().filter(|p| p.0 > 0.0).map(|p| (-p.0, p.1))).collect()
}

fn vessel(cv: &mut Canvas, v: &Shape, c: [u8; 3], a: u8, line: Option<f32>) {
    let s = cv.s;
    let [l, t, r, b] = v.around().map(|e| e * s);
    let thick = line.map(|w| (w * s).max(1.0));
    cv.shape(l, t, r, b, c, a, |x, y| {
        let d = v.far(x / s, y / s) * s;
        thick.map_or(d, |w| (d - w / 2.0).abs() - w / 2.0)
    });
}

fn centred(cv: &mut Canvas, f: &Font, x: f32, base: f32, text: &str, size: f32, c: [u8; 3]) {
    cv.text(f, x - width(f, text, size) / 2.0, base, text, size, c);
}

fn percent(v: f32) -> String {
    format!("{}", (v * 100.0).round())
}

/// The shield faces that are there.
fn faces(c: &Craft) -> impl Iterator<Item = (Shape, f32)> + '_ {
    let n = c.faces.len().min(4);
    let n = if n == 3 { 1 } else { n };
    c.faces.iter().take(n).enumerate().map(move |(i, v)| {
        let (to, half) = towards(i, n);
        (Shape::Wedge { at: AT, to, half, r: WEDGE }, *v)
    })
}

/// Everything of the craft's box that stands still, drawn anew only when a number changes.
pub fn craft_ground(look: &Look, c: &Craft) -> Picture {
    let s = look.scale;
    let mut cv = Canvas::new((CRAFT.0 * s) as usize, (CRAFT.1 * s) as usize, s);
    let f = &look.fonts;
    vessel(&mut cv, &Shape::Disc { at: AT, r: WEDGE.1 + 5.0 }, PILL, 120, None);
    let mut low = Vec::new();
    for (n, (shape, v)) in faces(c).enumerate() {
        vessel(&mut cv, &shape, PILL, GROUND, None);
        let colour = if c.off { EDGE } else { hue(look.accent, v) };
        vessel(&mut cv, &shape, colour, if c.off { 90 } else { 190 }, Some(1.2));
        if v < 0.995 && !c.off {
            low.push((towards(n, c.faces.len()).0, v));
        }
    }
    for (to, v) in low {
        let far = (WEDGE.0 + WEDGE.1) / 2.0;
        // One face all round has its number at the top.
        let to = if c.faces.len() == 1 { -TAU / 4.0 } else { to };
        centred(&mut cv, &f.bold, AT.0 + to.cos() * far, AT.1 + to.sin() * far + 4.0, &percent(v), 11.5, WHITE);
    }
    let hull = Shape::Hull { at: AT, corners: outline(c.kind) };
    vessel(&mut cv, &hull, PILL, 225, None);
    let v = c.hull.unwrap_or(1.0);
    vessel(&mut cv, &hull, if v < 0.5 { hue(RED, v.max(0.3)) } else { look.accent }, 235, Some(1.4));
    if let Some(v) = c.hull {
        centred(&mut cv, &f.bold, AT.0, AT.1 + 8.0, &percent(v), 17.0, WHITE);
        centred(&mut cv, &f.bold, AT.0, AT.1 + 18.0, "HULL", 8.5, WHITE);
    }
    let tank = |cv: &mut Canvas, n: usize, name: &str, own: [u8; 3], v: f32, minutes: Option<u16>| {
        let shape = Shape::Tube(TUBE[n]);
        vessel(cv, &shape, PILL, GROUND, None);
        vessel(cv, &shape, hue(own, v), 190, Some(1.2));
        let x = TUBE[n][0] + TUBE[n][2] / 2.0;
        // The words stand clear of the box's edge.
        centred(cv, &f.bold, x, 26.0, &format!("{}%", percent(v)), 14.0, if v < 0.25 { hue(own, v) } else { WHITE });
        let at = |w: f32| x.clamp(w / 2.0 + 2.0, CRAFT.0 - w / 2.0 - 2.0);
        centred(cv, &f.text, at(width(&f.text, name, 11.0)), 162.0, name, 11.0, SOFT);
        if let Some(m) = minutes {
            let left = if m >= 120 { format!("{} h", m / 60) } else { format!("{m} min") };
            centred(cv, &f.text, at(width(&f.text, &left, 11.0)), 176.0, &left, 11.0, if m < 5 { AMBER } else { SOFT });
        }
    };
    if !c.no_tanks {
        if let Some(v) = c.hydrogen {
            tank(&mut cv, 0, "Hydrogen", HYDROGEN, v, c.minutes[0]);
        }
        if let Some(v) = c.quantum {
            tank(&mut cv, 1, "Quantum", QUANTUM, v, c.minutes[1]);
        }
    }
    let words = if c.off {
        Some(("Shields off".to_owned(), SOFT))
    } else if !c.faces.is_empty() {
        let all = c.faces.iter().sum::<f32>() / c.faces.len() as f32;
        Some(if all < 0.02 { ("Shields down".to_owned(), RED) } else { (format!("Shields {}%", percent(all)), if all < 0.25 { AMBER } else { SOFT }) })
    } else {
        None
    };
    if let Some((words, colour)) = words {
        centred(&mut cv, &f.text, AT.0, 176.0, &words, 12.5, colour);
    }
    // Systems in trouble, side by side at the bottom.
    let wide: Vec<f32> = c.lamps.iter().take(5).map(|l| width(&f.bold, l.0, 10.5) + 12.0).collect();
    let mut x = (CRAFT.0 - wide.iter().sum::<f32>() - 4.0 * wide.len().saturating_sub(1) as f32) / 2.0;
    for ((name, bad), w) in c.lamps.iter().zip(wide) {
        cv.round([x, 182.0, w, 16.0], 3.0, 3.0, if *bad { RED } else { AMBER }, 255, None);
        cv.text(&f.bold, x + 6.0, 194.0, name, 10.5, INK);
        x += w + 4.0;
    }
    look.finish.put(cv.pic, s)
}

/// The levels as they stand at this moment, each with what it was: hull, both tanks, and the faces.
#[derive(Clone, Copy, Debug, Default)]
pub struct Levels {
    pub hull: (f32, f32),
    pub tanks: [(f32, f32); 2],
    pub faces: [(f32, f32); 4],
    /// How long ago each face was hit, in seconds.
    pub hit: [f32; 4],
}

/// Pours everything liquid into the craft's box.
pub fn craft(look: &Look, ground: &Picture, c: &Craft, l: &Levels, w: &Wave, t: f32) -> Picture {
    let mut pic = ground.clone();
    let s = look.scale;
    let flat = |_: usize| 0.0;
    let mut fill = |shape: Shape, (level, was): (f32, f32), colour: [u8; 3], seed: f32, thick: f32, soon: Option<f32>| {
        pour(&mut pic, s, (0.0, 0.0), &Vessel { shape, level, was, colour, seed, thick, within: false, soon, paper: look.finish == change::Finish::Ink }, w, &flat);
    };
    if !c.off {
        for (n, (shape, _)) in faces(c).enumerate() {
            fill(shape, l.faces[n], hue(look.accent, l.faces[n].0), n as f32 + 1.0, 0.72, None);
        }
    }
    if c.hull.is_some() {
        let v = l.hull.0;
        fill(Shape::Hull { at: AT, corners: outline(c.kind) }, l.hull, if v < 0.25 { RED } else if v < 0.5 { AMBER } else { [150, 190, 215] }, 6.0, 0.62, None);
    }
    if !c.no_tanks {
        for (n, (v, own)) in [(c.hydrogen, HYDROGEN), (c.quantum, QUANTUM)].into_iter().enumerate() {
            if v.is_some() {
                let soon = c.minutes[n].filter(|m| c.soon && *m <= 30).map(|m| l.tanks[n].0 * (1.0 - 1.0 / f32::from(m).max(1.0)));
                fill(Shape::Tube(TUBE[n]), l.tanks[n], hue(own, l.tanks[n].0), 11.0 + n as f32, 0.80, soon);
            }
        }
    }
    let mut cv = Canvas { pic, s, from: (0, 0) };
    if !c.off {
        for (n, (shape, v)) in faces(c).enumerate() {
            // Struck, a face lights up and sends a ring outwards; gone, its edge calls for a while.
            let hit = l.hit[n];
            if hit < 0.45 {
                let k = 1.0 - hit / 0.45;
                vessel(&mut cv, &shape, WHITE, (k * 210.0) as u8, Some(2.6));
                if let Shape::Wedge { at, to, half, .. } = shape {
                    let far = WEDGE.1 + 1.0 + (1.0 - k) * 9.0;
                    vessel(&mut cv, &Shape::Wedge { at, to, half: half * 0.8, r: (far, far + 1.6) }, WHITE, (k * 180.0) as u8, None);
                }
            } else if v < 0.02 && crate::beat::of(t * 1.6) < 0.6 {
                vessel(&mut cv, &shape, RED, 230, Some(2.2));
            }
        }
    }
    cv.pic
}

/// "142 m", "3.4 km".
pub fn metres(h: f32) -> (String, &'static str) {
    let h = h.max(0.0);
    match h {
        h if h < 10.0 => (format!("{h:.1}"), "m"),
        h if h < 1_000.0 => (format!("{}", h.round()), "m"),
        h if h < 10_000.0 => (format!("{}", (h / 10.0).round() * 10.0), "m"),
        h => (format!("{:.1}", h / 1000.0), "km"),
    }
}

/// Green, amber or red for how fast you come down.
fn sinks(v: f32) -> [u8; 3] {
    if v < 3.0 { GREEN } else if v < 7.0 { AMBER } else { RED }
}

/// The height as a scale that rolls past, with how fast you climb or sink beside it.
fn tape(look: &Look, g: &Ground) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let mut cv = Canvas::new((HEIGHT.0 * s) as usize, (HEIGHT.1 * s) as usize, s);
    let m = look.maker();
    let (left, top, wide, high) = (14.0, 24.0, 86.0, 136.0);
    let mid = top + high / 2.0;
    cv.bitten([left, top, wide, high], m, PILL, GROUND, None, &[]);
    cv.bitten([left, top, wide, high], m, look.accent, 90, Some(1.2), &[]);
    let step = match g.height {
        h if h < 200.0 => 5.0,
        h if h < 2_000.0 => 20.0,
        h if h < 10_000.0 => 100.0,
        _ => 1_000.0,
    };
    let (first, line) = ((g.height / step).floor() - 6.0, 12.5);
    for n in 0..14 {
        let v = (first + n as f32) * step;
        let y = mid - (v - g.height) / step * line;
        if v < 0.0 || y < top + 7.0 || y > top + high - 7.0 {
            continue;
        }
        let whole = (v / step).round() as i64 % 5 == 0;
        // It fades towards both ends, as on a drum.
        let a = 1.0 - ((y - mid).abs() / (high / 2.0)).powi(2);
        cv.round([left + 4.0, y - 0.7, if whole { 13.0 } else { 7.0 }, 1.4], 0.0, 0.0, SOFT, (a * 230.0) as u8, None);
        if whole && (y - mid).abs() > 17.0 {
            let text = if v >= 10_000.0 { format!("{}k", v / 1000.0) } else { format!("{v}") };
            let c = SOFT.map(|c| (f32::from(c) * (0.35 + 0.65 * a)) as u8);
            cv.text(&f.text, left + wide - 10.0 - width(&f.text, &text, 13.0), y + 4.6, &text, 13.0, c);
        }
    }
    if g.height < step * 5.6 {
        // The ground itself, coming up from below.
        let y = mid + g.height / step * line;
        if y < top + high - 3.0 {
            for n in 0..9 {
                let x = left + 5.0 + n as f32 * 9.0;
                cv.line((x, (y + 8.0).min(top + high - 2.0)), (x + 7.0, y + 1.0), 1.3, AMBER);
            }
            cv.line((left + 3.0, y), (left + wide - 3.0, y), 1.8, AMBER);
        }
    }
    let (number, unit) = metres(g.height);
    let drum = [left - 8.0, mid - 15.0, wide + 14.0, 30.0];
    cv.bitten(drum, Maker { cut: (m.cut.0.min(5.0), m.cut.1.min(5.0)), ..m }, INK, 245, None, &[]);
    cv.bitten(drum, Maker { cut: (m.cut.0.min(5.0), m.cut.1.min(5.0)), ..m }, look.accent, 255, Some(1.6), &[]);
    let w = width(&f.bold, &number, 21.0);
    cv.text(&f.bold, left + wide - 18.0 - w, mid + 7.5, &number, 21.0, WHITE);
    cv.text(&f.text, left + wide - 15.0, mid + 7.5, unit, 11.5, SOFT);
    // How fast it changes: an arrow that grows with it.
    let x = left + wide + 34.0;
    let long = (g.climb.abs() / 2.0).ln_1p() * 15.0;
    let colour = if g.climb < -0.5 { if g.height / -g.climb < 8.0 { RED } else if g.height / -g.climb < 20.0 { AMBER } else { look.accent } } else { look.accent };
    if g.climb.abs() >= 0.5 {
        let way = if g.climb > 0.0 { -1.0 } else { 1.0 };
        let end = mid + way * (12.0 + long.min(44.0));
        cv.line((x, mid + way * 6.0), (x, end), 3.0, colour);
        cv.line((x - 6.0, end - way * 6.0), (x, end), 3.0, colour);
        cv.line((x + 6.0, end - way * 6.0), (x, end), 3.0, colour);
        let text = format!("{}", g.climb.abs().round());
        let y = if way > 0.0 { mid - 9.0 } else { mid + 20.0 };
        centred(&mut cv, &f.bold, x, y, &text, 15.0, colour);
        centred(&mut cv, &f.text, x, y + 12.0 - if way > 0.0 { 26.0 } else { 0.0 }, "m/s", 10.5, SOFT);
    } else {
        cv.line((x - 8.0, mid), (x + 8.0, mid), 2.4, SOFT);
    }
    centred(&mut cv, &f.text, left + wide / 2.0, top + high + 17.0, if g.sea { "over the sea" } else { "over ground" }, 12.0, SOFT);
    cv.pic
}

/// The pad below you: rings that close in on it as you come down, and one that runs out with every beep.
fn pad(look: &Look, g: &Ground, tick: f32, t: f32) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let mut cv = Canvas::new((HEIGHT.0 * s) as usize, (HEIGHT.1 * s) as usize, s);
    let (x, y) = (HEIGHT.0 / 2.0, 104.0);
    const FLAT: f32 = 0.44;
    let sink = (-g.climb).max(0.0);
    let colour = sinks(sink);
    let ring = |cv: &mut Canvas, r: f32, thick: f32, c: [u8; 3], a: f32| {
        let (cx, cy, r, half) = (x * s, y * s, r * s, (thick * s / 2.0).max(0.6));
        cv.shape(cx - r, cy - r * FLAT, cx + r, cy + r * FLAT, c, (a.clamp(0.0, 1.0) * 255.0) as u8, move |px, py| {
            // Flat as seen from above and behind: near enough to a true distance for a thin line.
            let (dx, dy) = (px - cx, (py - cy) / FLAT);
            let far = dx.hypot(dy);
            (far - r).abs() * (dx.hypot(dy * FLAT * FLAT) / far.max(0.01)).max(FLAT) - half
        });
    };
    {
        let (cx, cy, r) = (x * s, y * s, 78.0 * s);
        cv.shape(cx - r, cy - r * FLAT, cx + r, cy + r * FLAT, PILL, 150, move |px, py| ((px - cx).hypot((py - cy) / FLAT) - r) * FLAT);
    }
    // The mark you come down on.
    ring(&mut cv, 17.0, 2.4, colour, 1.0);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        cv.line((x + dx * 5.0, y + dy * 5.0 * FLAT), (x + dx * 11.0, y + dy * 11.0 * FLAT), 1.8, colour);
    }
    let near = (g.height / crate::landing::NEAR).clamp(0.0, 1.0).powf(0.62);
    for n in 0..3 {
        let r = 19.0 + near * (22.0 + 18.0 * n as f32);
        ring(&mut cv, r, 1.8, colour, 0.95 - 0.25 * n as f32);
    }
    if tick < 0.45 {
        let k = tick / 0.45;
        ring(&mut cv, 17.0 + 60.0 * k, 3.2 * (1.0 - k) + 0.8, WHITE, (1.0 - k) * 0.9);
    }
    let (number, unit) = metres(g.height);
    let all = width(&f.bold, &number, 34.0) + 5.0 + width(&f.text, unit, 15.0);
    let over = cv.text(&f.bold, x - all / 2.0, 40.0, &number, 34.0, WHITE);
    cv.text(&f.text, over + 5.0, 40.0, unit, 15.0, SOFT);
    let text = if sink < 0.3 { "holding".to_owned() } else { format!("\u{2193} {sink:.1} m/s") };
    // The arrow is drawn: not every font has one.
    let words = text.trim_start_matches('\u{2193}').trim();
    let w = width(&f.bold, words, 15.0);
    centred(&mut cv, &f.bold, x + if sink < 0.3 { 0.0 } else { 8.0 }, 163.0, words, 15.0, if sink < 0.3 { SOFT } else { colour });
    if sink >= 0.3 {
        let (ax, ay) = (x - w / 2.0 - 5.0, 158.0);
        cv.line((ax, ay - 6.0), (ax, ay + 5.0), 2.2, colour);
        cv.line((ax - 4.5, ay + 0.5), (ax, ay + 5.0), 2.2, colour);
        cv.line((ax + 4.5, ay + 0.5), (ax, ay + 5.0), 2.2, colour);
    }
    if g.gear_up && crate::beat::of(t * 1.6) < 0.65 {
        let w = width(&f.bold, "GEAR UP", 14.0) + 20.0;
        cv.round([x - w / 2.0, 173.0, w, 22.0], 4.0, 4.0, RED, 255, None);
        centred(&mut cv, &f.bold, x, 189.0, "GEAR UP", 14.0, INK);
    }
    cv.pic
}

/// You are down: how it was, for as long as `since` runs.
fn down(look: &Look, touch: &Touch, since: f32) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let mut cv = Canvas::new((HEIGHT.0 * s) as usize, (HEIGHT.1 * s) as usize, s);
    let (x, m) = (HEIGHT.0 / 2.0, look.maker());
    let (stars, words) = touch.stars();
    let colour = match stars { 4.. => GREEN, 3 => look.accent, 2 => AMBER, _ => RED };
    cv.bitten([8.0, 34.0, HEIGHT.0 - 16.0, 132.0], m, PILL, 200, None, &[]);
    cv.bitten([8.0, 34.0, HEIGHT.0 - 16.0, 132.0], m, colour, 200, Some(1.6), &[]);
    centred(&mut cv, &f.word, x, 82.0, "DOWN", 44.0, WHITE);
    for n in 0..5 {
        // One after another, each a little larger as it comes.
        let k = ((since - 0.25 - n as f32 * 0.12) / 0.18).clamp(0.0, 1.0);
        let (cx, cy, lit) = (x + (n as f32 - 2.0) * 22.0, 101.0, n < stars && k > 0.0);
        let r = if lit { 7.0 + 4.0 * (1.0 - k) } else { 5.0 };
        let (px, py, r) = (cx * s, cy * s, r * s);
        cv.shape(px - r, py - r, px + r, py + r, if lit { colour } else { EDGE }, if lit { 255 } else { 120 }, move |a, b| ((a - px).abs() + (b - py).abs() - r) * std::f32::consts::FRAC_1_SQRT_2);
    }
    centred(&mut cv, &f.bold, x, 131.0, words, 17.0, colour);
    let how = format!("{:.1} m/s{}", touch.sink, if touch.best { ", softest yet" } else { "" });
    centred(&mut cv, &f.text, x, 152.0, &how, 12.5, SOFT);
    cv.pic
}

/// The height's box: the pad while you land, how it went once you are down, the scale otherwise.
pub fn height(look: &Look, g: Option<&Ground>, touch: Option<(&Touch, f32)>, tick: f32, t: f32) -> Option<Picture> {
    let pic = match (touch, g) {
        (Some((touch, since)), _) => down(look, touch, since),
        (_, Some(g)) if g.landing => pad(look, g, tick, t),
        (_, Some(g)) => tape(look, g),
        _ => return None,
    };
    Some(look.finish.put(pic, look.scale))
}

/// Closer than this many seconds it is not the sinking any more that you are told about.
pub const PULL: f32 = 4.0;

/// The call, in the middle of your view. It turns over twice a second: never often enough to do harm to eyes.
pub fn call(look: &Look, secs: f32, t: f32) -> Picture {
    let (s, f) = (look.scale, &look.fonts);
    let mut cv = Canvas::new((CALL.0 * s) as usize, (CALL.1 * s) as usize, s);
    let (x, bad) = (CALL.0 / 2.0, secs <= PULL);
    let (words, colour, size) = if bad { ("PULL UP", RED, 92.0) } else { ("SINK RATE", AMBER, 62.0) };
    let full = bad && (t * 2.0).fract() < 0.5;
    let wide = width(&f.word, words, size) + 150.0;
    let (top, high) = if bad { (8.0, 100.0) } else { (24.0, 72.0) };
    let m = Maker { colour, cut: (16.0, 16.0), round: 0.0, code: "" };
    let plate = [x - wide / 2.0, top, wide, high];
    cv.bitten(plate, m, if full { colour } else { PILL }, if full { 235 } else { 190 }, None, &[]);
    cv.bitten(plate, m, colour, 255, Some(if bad { 4.0 } else { 2.4 }), &[]);
    let ink = if full { INK } else { colour };
    centred(&mut cv, &f.word, x, top + high / 2.0 + size * 0.35, words, size, ink);
    // Arrows that climb on both sides.
    let k = crate::beat::of(t * 1.6);
    for side in [-1.0, 1.0] {
        let ax = x + side * (wide / 2.0 - 36.0);
        for n in 0..3 {
            let far = (n as f32 + k) / 3.0;
            let y = top + high - 14.0 - far * (high - 34.0);
            let a = (far * 4.0).min((1.0 - far) * 4.0).clamp(0.0, 1.0);
            let c = [0, 1, 2].map(|i| (f32::from(ink[i]) * a + f32::from(if full { colour } else { PILL }[i]) * (1.0 - a)) as u8);
            for way in [-1.0, 1.0] {
                cv.line((ax + way * 15.0, y + 6.0), (ax, y - 6.0), if bad { 5.0 } else { 3.6 }, c);
            }
        }
    }
    // The time that is left, running out towards the middle.
    let left = (secs / if bad { PULL } else { 8.0 }).clamp(0.0, 1.0) * (wide - 40.0);
    cv.round([x - (wide - 40.0) / 2.0, top + high + 8.0, wide - 40.0, 6.0], 3.0, 3.0, PILL, 200, None);
    cv.round([x - left / 2.0, top + high + 8.0, left.max(6.0), 6.0], 3.0, 3.0, colour, 255, None);
    cv.pic
}

/// So much of a picture, 0 to 1.
pub fn faded(mut p: Picture, left: f32) -> Picture {
    if left < 1.0 {
        let k = (left.max(0.0) * 256.0) as u32;
        p.rgba.chunks_exact_mut(4).for_each(|c| c[3] = (u32::from(c[3]) * k >> 8) as u8);
    }
    p
}

/// Side by side on one bottom line, and the call above: the headset has one picture for all.
pub fn together(below: &[Picture], above: Option<Picture>, gap: usize) -> Option<Picture> {
    let wide = below.iter().map(|p| p.w).sum::<usize>() + gap * below.len().saturating_sub(1);
    let high = below.iter().map(|p| p.h).max().unwrap_or(0);
    let over = above.as_ref().map_or(0, |p| p.h + if high > 0 { gap } else { 0 });
    let (w, h) = (wide.max(above.as_ref().map_or(0, |p| p.w)), high + over);
    if w == 0 || h == 0 {
        return None;
    }
    let mut all = Picture { w, h, rgba: vec![0; w * h * 4] };
    let mut put = |p: &Picture, x: usize, y: usize| {
        for row in 0..p.h {
            let to = ((y + row) * w + x) * 4;
            all.rgba[to..to + p.w * 4].copy_from_slice(&p.rgba[row * p.w * 4..(row + 1) * p.w * 4]);
        }
    };
    if let Some(p) = &above {
        put(p, (w - p.w) / 2, 0);
    }
    let mut x = (w - wide) / 2;
    for p in below {
        put(p, x, h - p.h);
        x += p.w + gap;
    }
    Some(all)
}
/// A picture in another size, each pixel the mean of those it covers.
pub fn shrunk(p: &Picture, k: f32) -> Picture {
    if (k - 1.0).abs() < 0.01 {
        return p.clone();
    }
    let (w, h) = (((p.w as f32 * k) as usize).max(1), ((p.h as f32 * k) as usize).max(1));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let (y0, y1) = (y * p.h / h, ((y + 1) * p.h / h).max(y * p.h / h + 1).min(p.h));
        for x in 0..w {
            let (x0, x1) = (x * p.w / w, ((x + 1) * p.w / w).max(x * p.w / w + 1).min(p.w));
            let mut sum = [0u32; 4];
            for yy in y0..y1 {
                for c in p.rgba[(yy * p.w + x0) * 4..(yy * p.w + x1) * 4].chunks_exact(4) {
                    let a = u32::from(c[3]);
                    (0..3).for_each(|i| sum[i] += u32::from(c[i]) * a);
                    sum[3] += a;
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            rgba.extend([sum[0], sum[1], sum[2]].map(|v| v.checked_div(sum[3]).unwrap_or(0) as u8));
            rgba.push((sum[3] / n.max(1)) as u8);
        }
    }
    Picture { w, h, rgba }
}

/// The same, made smaller only if it is wider than `most`.
pub fn fit(p: &Picture, most: usize) -> std::borrow::Cow<'_, Picture> {
    if p.w <= most { std::borrow::Cow::Borrowed(p) } else { std::borrow::Cow::Owned(shrunk(p, most as f32 / p.w as f32)) }
}

