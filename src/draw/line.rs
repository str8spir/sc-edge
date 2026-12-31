//! The line: the least that still says everything. One low bar at the bottom of the screen, the left hand's
//! buttons, the mode, the right hand's; what else there is stands in a second bar above.

use super::rails::{right_hand, rows, signs, signs_wide, wide, Mode, Row};
use super::*;

const TALL: f32 = 26.0;
/// Between one button and the next, and between a sign and its words.
const NEXT: f32 = 15.0;
const ASIDE: f32 = 6.0;
const GROUND: u8 = 190;
const GREEN: [u8; 3] = [70, 230, 130];
/// What goes in the lower bar, on either side of the mode, from the outside in.
const LOW: [[&str; 7]; 2] = [["l2", "l1", "up", "left", "right", "down", "l3"], ["r3", "cross", "circle", "square", "triangle", "r1", "r2"]];

fn row_wide(fonts: &Fonts, r: &Row, accent: [u8; 3], room: f32) -> f32 {
    signs_wide(r.set) + r.groups(fonts, r.lit, accent, room, false).iter().map(|g| ASIDE + wide(fonts, g)).sum::<f32>() + NEXT
}

/// A bar of buttons from `x` on.
#[allow(clippy::too_many_arguments)]
fn bar(cv: &mut Canvas, fonts: &Fonts, p: &Panel, look: Maker, accent: [u8; 3], rows: &[&Row], mut x: f32, y: f32, room: f32) {
    let total: f32 = rows.iter().map(|r| row_wide(fonts, r, accent, room)).sum::<f32>();
    if rows.is_empty() {
        return;
    }
    cv.bitten([x, y, total + 4.0, TALL], look, PILL, GROUND, None, &[]);
    cv.bitten([x, y, total + 4.0, TALL], look, accent, 60, Some(1.0), &[]);
    x += 2.0;
    let mid = y + TALL / 2.0;
    for r in rows {
        let w = row_wide(fonts, r, accent, room);
        let at = [x + 1.0, y + 1.5, w - 2.0, TALL - 3.0];
        let on = r.mark.filter(|m| m.on);
        if let Some((colour, a)) = if r.lit.is_some() { Some((WHITE, 70)) } else { on.map(|m| (if m.assumed { GREEN } else { accent }, 95)) } {
            cv.bitten(at, look, colour, a, None, &[]);
            cv.bitten(at, look, colour, 255, Some(1.3), &[]);
        }
        if let Some(colour) = r.call {
            cv.bitten(at, look, colour, if p.beat { 255 } else { 90 }, Some(2.2), &[]);
        }
        let aside = p.held != 0 && !r.lead && r.lit.is_none() && r.call.is_none();
        let mut to = x + NEXT / 2.0;
        signs(cv, fonts, r.set, r.either, to, mid, if r.lit.is_some() { r.set } else { 0 });
        to += signs_wide(r.set);
        for g in r.groups(fonts, r.lit, accent, room, aside) {
            to += ASIDE;
            for piece in &g {
                piece.put(cv, fonts, to, mid);
                to += piece.wide(fonts);
            }
        }
        x += w;
    }
}

pub fn draw(fonts: &Fonts, p: &Panel, scale: f32, split: bool) -> Parts {
    let flying = fonts.maker.filter(|_| p.tone != crate::hud::Tone::Alert);
    let accent = flying.map_or_else(|| fonts.look.accent(p.accent), |m| m.colour);
    let look = fonts.maker.unwrap_or(Maker { colour: accent, cut: (6.0, 6.0), round: 0.0, code: "" });
    let look = Maker { cut: (look.cut.0.min(7.0), look.cut.1.min(7.0)), round: look.round.min(12.0), ..look };
    let mut all = rows(p);
    all.sort_by_key(|r| !r.lead);
    let mut low: [Vec<&Row>; 2] = Default::default();
    let mut more: Vec<&Row> = Vec::new();
    for r in all.iter().filter(|r| p.held == 0 || r.buttons != p.held || r.either) {
        let side = usize::from(right_hand(r.set));
        if low[side].iter().any(|q| q.set == r.set) {
            continue;
        }
        if !r.either && LOW[side].iter().any(|n| r.set == buttons::bit(n)) { low[side].push(r) } else { more.push(r) }
    }
    for (side, list) in low.iter_mut().enumerate() {
        list.sort_by_key(|r| LOW[side].iter().position(|n| r.set == buttons::bit(n)));
    }

    // Words are cut shorter only when a bar would not fit the screen.
    let m = Mode::of(p);
    let mode = m.wide(fonts) + 28.0;
    let long = |list: &[&Row], room: f32| list.iter().map(|r| row_wide(fonts, r, accent, room)).sum::<f32>() + 4.0;
    let fits = |low: &[Vec<&Row>; 2], room: f32| 2.0 * long(&low[0], room).max(long(&low[1], room)) + mode + 30.0 <= WIDTH;
    // Too much for one bar: first the ways into layers go up to the other one, then the sticks' clicks.
    let up = [["l1", "l3"], ["r1", "r3"]];
    for n in 0..2 {
        for side in 0..2 {
            if !fits(&low, 240.0) && 2.0 * long(&low[side], 240.0) + mode + 30.0 > WIDTH {
                if let Some(at) = low[side].iter().position(|r| r.set == buttons::bit(up[side][n])) {
                    more.push(low[side].remove(at));
                }
            }
        }
    }
    let mut room = 240.0;
    while room > 50.0 && !fits(&low, room) {
        room *= 0.9;
    }
    let middle = WIDTH / 2.0;
    let above = HIGH + 14.0;
    let (y1, y0) = (above + TALL + 4.0, above);
    let high = y1 + TALL + 3.0;
    let low_bar = |x: f32, w: f32| [x, y1 - 2.0, w, TALL + 5.0];
    let regions = [low_bar(middle - 220.0, 440.0), low_bar(0.0, middle), low_bar(middle, middle), [0.0, 0.0, WIDTH, y1]];
    let mut cv = Sheets::new((WIDTH, high), split.then_some(regions), scale);
    let on = cv.on(MIDDLE);
    let box_ = [middle - mode / 2.0, y1, mode, TALL];
    on.bitten(box_, look, PILL, GROUND + 20, None, &[]);
    on.bitten(box_, look, if m.warning.is_empty() { accent } else { RED }, 230, Some(1.4), &[]);
    m.put(on, fonts, middle - mode / 2.0 + 14.0, y1 + TALL / 2.0, look, accent);
    let wide = long(&more, 240.0);
    let on = cv.on(MORE);
    bar(on, fonts, p, look, accent, &more, middle - wide / 2.0, y0, 240.0);
    alerts(on, fonts, p, middle, 4.0, accent);
    let left = middle - mode / 2.0 - 5.0 - long(&low[0], room);
    bar(cv.on(LEFT), fonts, p, look, accent, &low[0], left, y1, room);
    bar(cv.on(RIGHT), fonts, p, look, accent, &low[1], middle + mode / 2.0 + 5.0, y1, room);
    cv.done()
}
