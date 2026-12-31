//! The compact HUD: the D-pad and the face buttons laid out as on the pad, the mode between them,
//! and everything else in a thin line underneath. The strip stays as the other design.

use super::*;

/// How much the compact design says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Detail {
    /// Only the signs, until something is pressed, on or calling.
    Quiet,
    #[default]
    Compact,
    /// The hold and double press written under each.
    Full,
}

/// The corners and the colour of a ship's maker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Maker {
    pub(super) colour: [u8; 3],
    /// Top left and bottom right, then the other two.
    pub(super) cut: (f32, f32),
    pub(super) round: f32,
    /// The first letters of its ships' classes.
    pub(super) code: &'static str,
}

impl Maker {
    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn colour(&self) -> [u8; 3] {
        self.colour
    }
}

/// By the ship's class name in the game's data, such as "DRAK_Cutter".
pub fn maker(class: &str) -> Option<Maker> {
    let m = |colour, cut, round| Some(Maker { colour, cut, round, code: "" });
    let code = ["DRAK", "ANVL", "ORIG", "AEGS", "RSI", "CRUS", "MISC", "ARGO", "CNOU", "MRAI", "KRIG", "GRIN", "TMBL", "ESPR", "VNCL", "GLSN", "XIAN", "XNAA", "GAMA", "BANU"];
    let code = code.into_iter().find(|c| class.split('_').next() == Some(c))?;
    let made = match code {
        "DRAK" => m([255, 178, 26], (2.0, 11.0), 0.0),
        "ANVL" => m([183, 211, 106], (9.0, 9.0), 0.0),
        "ORIG" => m([214, 226, 255], (0.0, 0.0), 16.0),
        "AEGS" => m([63, 224, 208], (12.0, 2.0), 0.0),
        "RSI" => m([90, 169, 255], (7.0, 3.0), 3.0),
        "CRUS" => m([255, 168, 120], (0.0, 0.0), 9.0),
        "MISC" => m([110, 220, 170], (10.0, 10.0), 0.0),
        "ARGO" => m([255, 206, 72], (4.0, 4.0), 0.0),
        "CNOU" => m([255, 128, 78], (12.0, 0.0), 0.0),
        "MRAI" => m([255, 122, 178], (14.0, 0.0), 0.0),
        "KRIG" => m([190, 206, 222], (0.0, 10.0), 0.0),
        "GRIN" => m([214, 224, 84], (3.0, 3.0), 0.0),
        "TMBL" => m([222, 186, 124], (6.0, 6.0), 0.0),
        "ESPR" => m([172, 154, 255], (13.0, 5.0), 0.0),
        "VNCL" => m([216, 116, 255], (15.0, 0.0), 0.0),
        "GLSN" => m([150, 200, 130], (8.0, 4.0), 0.0),
        "XIAN" | "XNAA" | "GAMA" => m([96, 236, 176], (0.0, 0.0), 13.0),
        "BANU" => m([230, 166, 96], (0.0, 0.0), 11.0),
        _ => None,
    };
    made.map(|m| Maker { code, ..m })
}

const CW: f32 = 172.0;
const PLATE: f32 = 214.0;
const SIDE: f32 = 2.0 * CW + 6.0;
const ALL: f32 = SIDE * 2.0 + PLATE + 24.0;
const EXTRA_HIGH: f32 = 28.0;
/// The gauges' line in the middle.
const GAUGES: f32 = 24.0;
const DPAD: [&str; 4] = ["up", "left", "right", "down"];
const FACE: [&str; 4] = ["triangle", "square", "circle", "cross"];

impl Canvas {
    /// A box with two corners cut off, or rounded for the makers who do that.
    fn plate(&mut self, r: [f32; 4], m: Maker, c: [u8; 3], a: u8, outline: Option<f32>) {
        if m.round > 0.0 {
            return self.round(r, m.round, m.round, c, a, outline);
        }
        let s = self.s;
        let [x, y, w, h] = r.map(|v| v * s);
        let (main, other) = (m.cut.0 * s, m.cut.1 * s);
        let line = outline.map(|o| (o * s).max(1.0));
        self.shape(x, y, x + w, y + h, c, a, move |px, py| {
            let (l, t, rr, b) = (px - x, py - y, x + w - px, y + h - py);
            let k = std::f32::consts::FRAC_1_SQRT_2;
            let d = (-l).max(-t).max(-rr).max(-b);
            let d = d.max((main - l - t) * k).max((main - rr - b) * k).max((other - rr - t) * k).max((other - l - b) * k);
            line.map_or(d, |thick| d.max(-d - thick))
        });
    }
}

/// The text made to fit: smaller first, then cut short.
pub(super) fn fit(f: &Font, text: &str, mut size: f32, least: f32, room: f32) -> (String, f32) {
    while size > least && width(f, text, size) > room {
        size -= 0.5;
    }
    let mut t = text.to_owned();
    if width(f, &t, size) > room {
        while !t.is_empty() && width(f, &t, size) + width(f, "\u{2026}", size) > room {
            t.pop();
        }
        t.push('\u{2026}');
    }
    (t, size)
}

pub(super) fn hold_arrow(cv: &mut Canvas, x: f32, mid: f32, c: [u8; 3]) {
    cv.line((x, mid - 6.0), (x, mid + 2.0), 1.8, c);
    cv.line((x - 3.5, mid - 1.5), (x, mid + 2.0), 1.8, c);
    cv.line((x + 3.5, mid - 1.5), (x, mid + 2.0), 1.8, c);
    cv.line((x - 5.0, mid + 6.0), (x + 5.0, mid + 6.0), 1.8, c);
}

/// One button of the pad: what it does, whether that is on, and whether it is pressed.
#[allow(clippy::too_many_arguments)]
fn cell(cv: &mut Canvas, fonts: &Fonts, p: &Panel, one: &Pill, sign: usize, r: [f32; 4], look: Maker, accent: [u8; 3]) {
    let [x, y, w, h] = r;
    let pressed = one.buttons != 0 && p.down & one.buttons == one.buttons;
    let long = one.buttons != 0 && p.long & one.buttons == one.buttons;
    let at = if pressed { pressed_part(one, long) } else { 0 };
    let part = &one.parts[at];
    let on = one.parts[0].mark.is_some_and(|m| m.on && !m.assumed);
    let calling = p.glow.filter(|g| g.0 & one.buttons == one.buttons);
    // A count is news too: decoys and noise left.
    let quiet = (fonts.detail == Detail::Quiet || one.known) && !pressed && !on && calling.is_none() && !part.label.contains(':');
    if quiet {
        return mark(cv, fonts, sign, x + 4.0, y + h / 2.0);
    }
    cv.plate(r, look, PILL, 212, None);
    if on {
        cv.plate(r, look, accent, 100, None);
    }
    if pressed {
        cv.plate(r, look, WHITE, 62, None);
    }
    let (edge, strength, thick) = if pressed { (WHITE, 255, 2.0) } else if on { (accent, 255, 1.8) } else { (accent, 95, 1.0) };
    cv.plate(r, look, edge, strength, Some(thick));
    let full = fonts.detail == Detail::Full;
    let mid = y + h / 2.0;
    mark(cv, fonts, sign, x + 4.0, mid);
    // From the right: the state, then how else the button can be pressed.
    let mut end = x + w - 9.0;
    if let Some(m) = one.parts[0].mark {
        let c = if m.on { if m.assumed { [70, 230, 130] } else { WHITE } } else { SOFT };
        cv.round([end - 9.0, mid - 4.5, 9.0, 9.0], 4.5, 4.5, c, 255, (!m.on).then_some(1.5));
        end -= 14.0;
        if m.assumed {
            cv.text(&fonts.bold, end - 5.0, mid + 4.0, "?", 11.0, SOFT);
            end -= 8.0;
        }
    }
    // Full writes out the further ways, but the tile's own word has to say its way too.
    let shown = |how: &str| if full { part.how == how } else { one.parts.iter().any(|q| q.how == how) };
    if !pressed {
        if shown("2x") {
            end -= width(&fonts.bold, "2\u{d7}", 11.0);
            cv.text(&fonts.bold, end, mid + 4.0, "2\u{d7}", 11.0, SOFT);
            end -= 5.0;
        }
        if shown("hold") {
            hold_arrow(cv, end - 5.0, mid, SOFT);
            end -= 14.0;
        }
    }
    let mut tx = x + 37.0;
    let low = part.label.to_lowercase();
    let wheel = if low.contains("grenade wheel") {
        Some(fonts.look.colour("grenade", [255, 128, 40]))
    } else if low.contains("med wheel") {
        Some(fonts.look.colour("med", [70, 230, 130]))
    } else {
        None
    };
    if pressed && part.how == "hold" {
        hold_arrow(cv, tx + 5.0, mid, WHITE);
        tx += 15.0;
    }
    let others = one.parts.iter().enumerate().filter(|(n, _)| *n != at).map(|(_, q)| if q.how.is_empty() { q.label.clone() } else { format!("{}: {}", q.how, q.label.to_lowercase()) }).collect::<Vec<_>>().join(", ");
    let two = full && !others.is_empty();
    let (text, size) = fit(&fonts.bold, &part.label, 15.5, 11.5, end - tx - 2.0);
    cv.text(&fonts.bold, tx, if two { y + 17.0 } else { mid + 5.5 }, &text, size, wheel.unwrap_or(WHITE));
    if two {
        let (small, size) = fit(&fonts.text, &others, 11.5, 9.5, x + w - 8.0 - tx);
        cv.text(&fonts.text, tx, y + h - 7.0, &small, size, SOFT);
    }
    if let Some((_, colour)) = calling {
        glow(cv, r, colour, p.beat);
    }
}

/// A button that is not on the two clusters, as a short chip: how wide, and drawn if `cv` is given.
/// With both, the layer's button does something by itself too: one chip says both.
struct Extra<'a> {
    pill: Option<&'a Pill>,
    tab: Option<&'a crate::hud::Tab>,
}

fn extra(fonts: &Fonts, p: &Panel, e: &Extra, draw: Option<(&mut Canvas, f32, f32, Maker, [u8; 3])>) -> f32 {
    let (set, either, label, on, pressed) = match (e.pill, e.tab) {
        (Some(one), _) => {
            let (set, _) = shown(one, p.held);
            let pressed = one.buttons != 0 && p.down & one.buttons == one.buttons;
            let at = if pressed { pressed_part(one, p.long & one.buttons == one.buttons) } else { 0 };
            let q = &one.parts[at];
            let label = if q.how == "2x" { format!("2\u{d7} {}", q.label) } else { q.label.clone() };
            (set, one.either, label, one.parts[0].mark.is_some_and(|m| m.on && !m.assumed), pressed)
        }
        (_, Some(t)) => (t.buttons, false, capital(&t.name.to_lowercase()), false, t.active),
        _ => return 0.0,
    };
    let marks_wide = if set == 0 { 0.0 } else { marks_width(fonts, set) + 6.0 };
    // A layer opens while its button is held.
    let layer = e.tab.map(|t| capital(&t.name.to_lowercase())).filter(|_| e.pill.is_some());
    let first = if e.pill.is_none() && e.tab.is_some_and(|t| t.how == "hold") { 14.0 } else { 0.0 };
    let more = layer.as_ref().map_or(0.0, |l| 24.0 + width(&fonts.text, l, 13.5));
    let w = 6.0 + marks_wide + first + width(&fonts.text, &label, 13.5) + more + 10.0;
    if let Some((cv, x, y, look, accent)) = draw {
        let r = [x, y, w, EXTRA_HIGH];
        cv.plate(r, look, PILL, 200, None);
        if on {
            cv.plate(r, look, accent, 100, None);
            cv.plate(r, look, accent, 255, Some(1.6));
        }
        if pressed {
            cv.plate(r, look, WHITE, 62, None);
            cv.plate(r, look, WHITE, 255, Some(1.6));
        }
        let mut at = x + 6.0;
        if set != 0 {
            at = marks(cv, fonts, at, y + EXTRA_HIGH / 2.0, set, either) + 6.0;
        }
        let mid = y + EXTRA_HIGH / 2.0;
        if first > 0.0 {
            hold_arrow(cv, at + 5.0, mid, SOFT);
            at += first;
        }
        cv.text(&fonts.text, at, mid + 5.0, &label, 13.5, ALT);
        if let Some(l) = layer {
            at += width(&fonts.text, &label, 13.5) + 24.0;
            hold_arrow(cv, at - 9.0, mid, SOFT);
            cv.text(&fonts.text, at, mid + 5.0, &l, 13.5, ALT);
        }
    }
    w
}

/// Whether this panel is one the compact design can lay out; a setup menu is a list and stays a strip.
pub fn fits(p: &Panel) -> bool {
    p.chips.iter().all(|c| c.buttons != 0)
}

pub fn parts(fonts: &Fonts, p: &Panel, scale: f32, split: bool) -> Parts {
    let chips = pills(&p.chips);
    let mut slots: [[Option<&Pill>; 4]; 2] = [[None; 4]; 2];
    let mut triggers: [Option<&Pill>; 2] = [None; 2];
    let mut rest: Vec<Extra> = Vec::new();
    for one in &chips {
        let (set, lead) = shown(one, p.held);
        let is = |n: &str| !one.either && set == crate::buttons::bit(n);
        let mut placed = false;
        for (side, names) in [DPAD, FACE].iter().enumerate() {
            if let Some(i) = names.iter().position(|n| is(n)) {
                // Of two on one button, the one that goes with the held layer wins.
                match slots[side][i] {
                    Some(there) if !lead || shown(there, p.held).1 => {}
                    _ => {
                        if let Some(there) = slots[side][i].replace(one) {
                            rest.push(Extra { pill: Some(there), tab: None });
                        }
                        placed = true;
                    }
                }
            }
        }
        for (i, n) in ["l2", "r2"].iter().enumerate() {
            if !placed && is(n) && triggers[i].is_none() {
                triggers[i] = Some(one);
                placed = true;
            }
        }
        if !placed {
            rest.push(Extra { pill: Some(one), tab: None });
        }
    }
    for t in p.legend.iter().filter(|t| t.buttons != 0) {
        match rest.iter_mut().find(|e| e.tab.is_none() && e.pill.is_some_and(|one| !one.either && one.buttons == t.buttons)) {
            Some(e) => e.tab = Some(t),
            None => rest.push(Extra { pill: None, tab: Some(t) }),
        }
    }

    // The extras wrap into lines no wider than the clusters.
    let mut lines: Vec<(Vec<(&Extra, f32)>, f32)> = Vec::new();
    for e in &rest {
        let w = extra(fonts, p, e, None);
        match lines.last_mut() {
            Some((line, wide)) if *wide + 5.0 + w <= ALL => {
                line.push((e, w));
                *wide += 5.0 + w;
            }
            _ => lines.push((vec![(e, w)], w)),
        }
    }

    let cell_high = if fonts.detail == Detail::Full { 40.0 } else { 34.0 };
    let cluster = cell_high * 3.0 + 8.0;
    // The height does not follow what is there: a window that changes size flickers.
    let room = lines.len().max(2) as f32 * (EXTRA_HIGH + 4.0);
    let above = HIGH + 20.0;
    let high = above + cluster + 8.0 + room;
    let flying = fonts.maker.filter(|_| p.tone != crate::hud::Tone::Alert);
    let look = fonts.maker.unwrap_or(Maker { colour: fonts.look.accent(p.accent), cut: (7.0, 7.0), round: 0.0, code: "" });
    let accent = flying.map_or_else(|| fonts.look.accent(p.accent), |m| m.colour);

    // Content stands on the bottom line.
    let used = lines.len() as f32 * (EXTRA_HIGH + 4.0);
    let top = high - used - 8.0 - cluster;
    let x0 = (WIDTH - ALL) / 2.0;
    // Apart, what stands under the clusters goes above them, where its number of lines moves nothing else.
    let (top, high) = if split { (above + room + 8.0, above + room + cluster + 16.0) } else { (top, high) };
    let side = |x: f32| [x - 10.0, top - 8.0, SIDE + 20.0, cluster + 16.0];
    let regions = [[x0 + SIDE, top - 8.0, PLATE + 24.0, cluster + 16.0], side(x0), side(x0 + SIDE + PLATE + 24.0), [x0 - 60.0, 0.0, ALL + 120.0, above + room + 4.0]];
    let mut cv = Sheets::new((WIDTH, high), split.then_some(regions), scale);
    for (side, left) in [x0, x0 + SIDE + PLATE + 24.0].into_iter().enumerate() {
        for i in 0..4 {
            let Some(one) = slots[side][i] else { continue };
            let (dx, row) = [((CW + 6.0) / 2.0, 0.0), (0.0, 1.0), (CW + 6.0, 1.0), ((CW + 6.0) / 2.0, 2.0)][i];
            let name = [DPAD, FACE][side][i];
            let sign = NAMES.iter().position(|n| n.0 == name).expect("a button");
            cell(cv.on(LEFT + side), fonts, p, one, sign, [left + dx, top + row * (cell_high + 4.0), CW, cell_high], look, accent);
        }
    }

    // The mode in the middle, with what the triggers do.
    let all = &mut cv;
    let cv = all.on(MIDDLE);
    let px = x0 + SIDE + 12.0;
    let item = p.sub == "ITEM";
    let warning = ["NOT HIDDEN", "NO CONTROLLER", "NO GAME", "OFF"].iter().any(|w| p.status.contains(w));
    let under = if warning { p.status.clone() } else if item { String::new() } else { p.sub.to_lowercase().replace("nav", "NAV").replace("scm", "SCM") };
    // As high as what it has to say, in the middle between the two sides.
    let said = (0..2).filter(|&i| triggers[i].is_some() || item).count() as f32;
    // The second line goes beside the name where the gauges need its place.
    let need = |head: f32| head + GAUGES + said * 21.0 + 4.0 <= cluster;
    let beside = !under.is_empty() && !warning && !p.gauges.is_empty() && !need(54.0) && need(38.0);
    let head = if under.is_empty() || beside { 38.0 } else { 54.0 };
    let gauged = !p.gauges.is_empty() && need(head);
    let tall = (head + if gauged { GAUGES } else { 0.0 } + if said > 0.0 { said * 21.0 + 4.0 } else { 0.0 }).min(cluster);
    // Next to filling it anyway: then it goes from edge to edge.
    let tall = if cluster - tall < 14.0 { cluster } else { tall };
    let (whole, top) = (top, top + (cluster - tall) / 2.0);
    let r = [px, top, PLATE, tall];
    cv.plate(r, look, [DEEP[0], DEEP[1], DEEP[2]], 200, None);
    cv.plate(r, look, accent, 120, Some(1.2));
    cv.round([px + 14.0, top, PLATE - 28.0, 3.0], 1.5, 1.5, accent, 255, None);
    // A held layer goes by its name, not by its button.
    let layer = p.legend.iter().find(|t| t.active && t.buttons != 0).filter(|_| p.badge.starts_with("HOLD "));
    let name = if item { "Held item".to_owned() } else if let Some(t) = layer { capital(&t.name.to_lowercase()) } else { capital(&p.badge.to_lowercase()).replace("Zero-g", "Zero G").replace("Mobiglas", "mobiGlas").replace("l1", "L1").replace("r1", "R1").replace("Scm", "SCM") };
    let middle = px + PLATE / 2.0;
    let aside = if beside { width(&fonts.text, &under, 13.0) + 8.0 } else { 0.0 };
    let (text, size) = fit(&fonts.bold, &name, 22.0, 14.0, PLATE - 16.0 - aside);
    let end = cv.text(&fonts.bold, middle - (width(&fonts.bold, &text, size) + aside) / 2.0, top + 30.0, &text, size, accent);
    if beside {
        cv.text(&fonts.text, end + 8.0, top + 30.0, &under, 13.0, SOFT);
    } else if !under.is_empty() {
        let (text, size) = fit(&fonts.text, &under, 12.5, 9.0, PLATE - 16.0);
        cv.text(&fonts.text, middle - width(&fonts.text, &text, size) / 2.0, top + 48.0, &text, size, if warning { RED } else { SOFT });
    }
    if gauged {
        // Whatever is left over goes above and below them.
        let spare = tall - head - GAUGES - if said > 0.0 { said * 21.0 + 4.0 } else { 0.0 };
        let wide = (PLATE - 20.0) / p.gauges.len() as f32;
        let y = top + head + spare / 2.0;
        for (n, (name, v)) in p.gauges.iter().enumerate() {
            let x = px + 10.0 + n as f32 * wide;
            let colour = if *v < 25 { RED } else if *v < 50 { AMBER } else { accent };
            // Four of them have less room for their names.
            let name = match *name { "Shields" if p.gauges.len() > 3 => "Shield", "Hydrogen" if p.gauges.len() > 3 => "Hydro", "Quantum" if p.gauges.len() > 3 => "Quant", n => n };
            let (text, size) = fit(&fonts.text, &format!("{name} {v}"), 11.5, 8.5, wide - 2.0);
            cv.text(&fonts.text, x + (wide - width(&fonts.text, &text, size)) / 2.0, y + 9.0, &text, size, if *v < 50 { colour } else { WHITE });
            let bar = [x + 4.0, y + 13.0, wide - 8.0, 4.0];
            cv.round(bar, 2.0, 2.0, WHITE, 40, None);
            cv.round([bar[0], bar[1], (bar[2] * f32::from(*v) / 100.0).max(3.0), bar[3]], 2.0, 2.0, colour, 255, None);
        }
    }
    let mut below = said;
    for (i, tag) in ["L2", "R2"].iter().enumerate() {
        let part = triggers[i].map(|one| {
            let pressed = p.down & one.buttons == one.buttons;
            (one.parts[if pressed { pressed_part(one, p.long & one.buttons == one.buttons) } else { 0 }].label.clone(), pressed, p.glow.filter(|g| g.0 & one.buttons == one.buttons))
        });
        let click = item.then(|| (["Right click", "Left click"][i].to_owned(), false, None));
        let Some((label, pressed, calling)) = part.or(click) else { continue };
        let line = [px + 8.0, top + tall - 4.0 - below * 21.0, PLATE - 16.0, 19.0];
        below -= 1.0;
        cv.round(line, 4.0, 4.0, WHITE, if pressed { 70 } else { 14 }, None);
        cv.text(&fonts.bold, line[0] + 8.0, line[1] + 14.0, tag, 12.0, accent);
        let (text, size) = fit(&fonts.text, &label, 13.0, 9.5, line[2] - 40.0);
        cv.text(&fonts.text, line[0] + 32.0, line[1] + 14.0, &text, size, WHITE);
        if let Some((_, colour)) = calling {
            glow(cv, line, colour, p.beat);
        }
    }

    let cv = all.on(MORE);
    let mut y = if split { above + room - used } else { whole + cluster + 8.0 };
    for (line, wide) in &lines {
        let mut x = (WIDTH - wide) / 2.0;
        for (e, w) in line {
            extra(fonts, p, e, Some((cv, x, y, look, accent)));
            x += w + 5.0;
        }
        y += EXTRA_HIGH + 4.0;
    }

    // What matters for the moment, just above.
    alerts(cv, fonts, p, WIDTH / 2.0, if split { above + room - used } else { whole } - HIGH - 10.0, accent);
    std::mem::replace(all, Sheets { all: Vec::new(), split }).done()
}
