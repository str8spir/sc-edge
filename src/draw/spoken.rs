//! What can be said now, while the voice button is held, and what became of it.

use super::*;
use crate::voice::commands::Command;
use crate::voice::Verdict;

const CELL: [f32; 2] = [262.0, 30.0];
const GAP: f32 = 6.0;
const EDGE: f32 = 14.0;
const HEAD: f32 = 36.0;
const GREEN: [u8; 3] = [92, 235, 130];

/// `ready`: the button is down. `on`: whether the thing a command switches is on, where the game tells.
pub fn commands(fonts: &Fonts, list: &[Command], ready: bool, verdict: Option<Verdict>, on: impl Fn(&str) -> Option<bool>, accent: [u8; 3], scale: f32) -> Picture {
    // Read down the columns: as many as leave the fewest empty places, but not tall.
    let blank = |across: usize| (list.len().div_ceil(across) * across - list.len(), across);
    let across = (2..=4).filter(|a| list.len().div_ceil(*a) <= 7).min_by_key(|a| blank(*a)).unwrap_or(4);
    let rows = list.len().div_ceil(across).max(1);
    let wide = EDGE * 2.0 + across as f32 * (CELL[0] + GAP) - GAP;
    let high = HEAD + rows as f32 * (CELL[1] + 4.0) + 8.0;
    let (w, h) = ((wide * scale) as usize, (high * scale) as usize);
    let mut cv = Canvas::new(w, h, scale);
    cv.round([0.0, 0.0, wide, high], 14.0, 14.0, [DEEP[0], DEEP[1], DEEP[2]], 205, None);
    cv.round([0.6, 0.6, wide - 1.2, high - 1.2], 14.0, 14.0, accent, 90, Some(1.2));
    let (title, colour) = match verdict {
        Some(Verdict::Sent(_)) => ("Done", GREEN),
        Some(Verdict::Unsure(_)) => ("Not sure I heard that: say it again", AMBER),
        Some(Verdict::Nothing) => ("Not understood", RED),
        None if ready => ("Say one, then let go", accent),
        None => ("Hold R1 as well and say one", SOFT),
    };
    cv.round([EDGE, 14.0, 9.0, 9.0], 4.5, 4.5, colour, 255, None);
    cv.text(&fonts.bold, EDGE + 18.0, 24.0, title, 16.0, colour);
    for (i, c) in list.iter().enumerate() {
        let (x, y) = (EDGE + (i / rows) as f32 * (CELL[0] + GAP), HEAD + (i % rows) as f32 * (CELL[1] + 4.0));
        let said = match verdict {
            Some(Verdict::Sent(n)) if n == i => Some(GREEN),
            Some(Verdict::Unsure(n)) if n == i => Some(AMBER),
            _ => None,
        };
        let r = [x, y, CELL[0], CELL[1]];
        cv.round(r, 8.0, 8.0, said.unwrap_or(accent), if said.is_some() { 110 } else { 22 }, None);
        if let Some(colour) = said {
            cv.round(r, 8.0, 8.0, colour, 230, Some(1.4));
        }
        let quiet = matches!(verdict, Some(Verdict::Sent(_))) && said.is_none();
        let mut words = c.say.iter();
        let first = words.next().map_or("", String::as_str);
        let first = first[..first.len().min(1)].to_uppercase() + first.get(1..).unwrap_or("");
        let end = cv.text(&fonts.bold, x + 10.0, y + 20.5, &first, 15.0, if quiet { SOFT } else { WHITE });
        let state = on(&c.id);
        let room = x + CELL[0] - if state.is_some() { 26.0 } else { 10.0 };
        // What it does, where the words do not say so.
        let does = c.t.to_lowercase();
        let plain = c.say.first().is_some_and(|w| w.split(' ').all(|w| does.split(' ').any(|d| d == w)));
        // One way or the other goes too: "gear down / gear up".
        let ways = c.on.as_ref().zip(c.off.as_ref()).map(|(a, b)| format!("{} / {}", a.say[0], b.say[0]));
        let short = ways.as_ref().and(c.on.as_ref()).filter(|w| w.say[0].ends_with(" on")).map(|_| "on / off".to_owned());
        let or = words.next().map(|w| format!("or {w}"));
        let other = if plain { [ways, short, or] } else { [ways, short, Some(c.t.clone())] };
        let other = other.into_iter().flatten().find(|w| end + 8.0 + width(&fonts.text, w, 12.5) <= room);
        if let Some(w) = other {
            cv.text(&fonts.text, end + 8.0, y + 20.5, &w, 12.5, SOFT);
        }
        if let Some(on) = state {
            let dot = [x + CELL[0] - 19.0, y + CELL[1] / 2.0 - 4.5, 9.0, 9.0];
            cv.round(dot, 4.5, 4.5, if on { WHITE } else { SOFT }, 230, (!on).then_some(1.5));
        }
    }
    cv.pic
}
