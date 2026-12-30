//! A small keyboard on the HUD, typed with the pad while a button is held: for the inventory's search box.
//! The real mouse stays where it is, so the box keeps the keys.

use crate::buttons::{self, Buttons};
use crate::map::{Key, PULSE};
use crate::pad::Input;
use std::collections::VecDeque;

/// The rows of keys; '<' takes back a letter, '_' is a space, '^' is Enter, '!' closes the keyboard.
pub const ROWS: [&str; 4] = ["1234567890!", "qwertyuiop", "asdfghjkl<", "zxcvbnm.^_"];

pub const ENTER: u16 = 0x1C;

/// The left Shift key.
const SHIFT: Key = (0x2A, false);

/// The key that writes this, and whether with Shift, on the American keyboard the game reads.
pub fn code(c: char) -> Option<(u16, bool)> {
    const PLAIN: [(char, u16); 11] = [('-', 0x0C), ('=', 0x0D), ('[', 0x1A), (']', 0x1B), (';', 0x27), ('\'', 0x28), (',', 0x33), ('.', 0x34), ('/', 0x35), (' ', 0x39), ('\u{8}', 0x0E)];
    const SHIFTED: [(char, u16); 16] = [('!', 0x02), ('@', 0x03), ('#', 0x04), ('$', 0x05), ('%', 0x06), ('&', 0x08), ('*', 0x09), ('(', 0x0A), (')', 0x0B), ('_', 0x0C), ('+', 0x0D), (':', 0x27), ('"', 0x28), ('<', 0x33), ('>', 0x34), ('?', 0x35)];
    let of = |list: &[(char, u16)]| list.iter().find(|x| x.0 == c).map(|x| x.1);
    match c {
        'a'..='z' | '0'..='9' => Some((scan(c), false)),
        'A'..='Z' => Some((scan(c.to_ascii_lowercase()), true)),
        _ => of(&PLAIN).map(|k| (k, false)).or_else(|| of(&SHIFTED).map(|k| (k, true))),
    }
}

/// Scan codes, as the keyboard sends them.
fn scan(c: char) -> u16 {
    match c {
        '1'..='9' => 0x02 + (c as u16 - '1' as u16),
        '0' => 0x0B,
        '<' => 0x0E,
        '_' => 0x39,
        '^' => ENTER,
        '.' => 0x34,
        _ => [("qwertyuiop", 0x10), ("asdfghjkl", 0x1E), ("zxcvbnm", 0x2C)]
            .iter()
            .find_map(|(row, first)| row.find(c).map(|i| first + i as u16))
            .unwrap_or(0x39),
    }
}

#[derive(Default)]
pub struct Keyboard {
    pub open: bool,
    /// Where the marker is, in keys.
    at: (f32, f32),
    finger: Option<(u8, u16, u16)>,
    was: Buttons,
    typing: Option<(Key, f64)>,
    last_t: f64,
    /// Closed by its own key: it stays away until no longer asked for.
    dismissed: bool,
    /// Spoken words on their way into the box: what is left of them, and since when the first one's key is down.
    out: VecDeque<char>,
    since: Option<f64>,
    /// How many letters the last spoken words were, for taking them back.
    last: usize,
    /// Whether the next spoken words want a space before them.
    apart: bool,
    /// The same before the last ones.
    before: bool,
}

/// How long the key of a spoken letter is down, and then up.
const DOWN: f64 = 0.02;
const UP: f64 = 0.015;

impl Keyboard {
    /// The key marked now: column and row.
    pub fn marked(&self) -> (usize, usize) {
        (self.at.0 as usize, self.at.1 as usize)
    }

    fn shift(&mut self, dx: f32, dy: f32) {
        self.at.1 = (self.at.1 + dy).clamp(0.0, 3.99);
        let wide = ROWS[self.at.1 as usize].len() as f32;
        self.at.0 = (self.at.0 + dx).clamp(0.0, wide - 0.01);
    }

    pub fn dismiss(&mut self) {
        self.close();
        self.dismissed = true;
    }

    fn close(&mut self) {
        (self.open, self.finger, self.typing) = (false, None, None);
        self.out.clear();
        (self.since, self.last, self.apart) = (None, 0, false);
    }

    /// Types this into the box, as fast as a game takes it.
    pub fn write(&mut self, text: &str) {
        let space = self.apart && !text.is_empty();
        let from = self.out.len();
        self.before = self.apart;
        self.out.extend(space.then_some(' ').into_iter().chain(text.chars()).filter(|&c| code(c).is_some()));
        self.last = self.out.len() - from;
        self.apart |= self.last > 0;
    }

    /// Whether spoken words can be taken back, and whether some are still on their way.
    pub fn spoken(&self) -> (bool, bool) {
        (self.last > 0, !self.out.is_empty())
    }

    /// The keys to hold down now for the spoken words.
    fn writing(&mut self, t: f64) -> Vec<Key> {
        let Some((key, shift)) = self.out.front().copied().and_then(code) else { return Vec::new() };
        let since = *self.since.get_or_insert(t);
        if t - since >= DOWN + UP {
            // Nothing down for this turn, however late it is: or two of the same letter would be one long press.
            self.out.pop_front();
            self.since = None;
            return Vec::new();
        }
        // Shift first, and it goes up with the letter.
        if t - since < DOWN { shift.then_some(SHIFT).into_iter().chain([(key, false)]).collect() } else { Vec::new() }
    }

    /// Takes the pad while `wanted`; returns the keys to hold down now, if something is typed.
    pub fn step(&mut self, t: f64, input: &Input, wanted: bool) -> Vec<Key> {
        let dt = (t - self.last_t).clamp(0.0, 0.05) as f32;
        self.last_t = t;
        if !wanted {
            self.close();
            self.was = input.buttons;
            self.dismissed = false;
            return Vec::new();
        }
        if self.dismissed {
            self.was = input.buttons;
            return Vec::new();
        }
        if !self.open {
            (self.open, self.at, self.was) = (true, (4.5, 1.5), input.buttons);
        }
        let new = input.buttons & !self.was;
        self.was = input.buttons;
        let pressed = |n: &str| new & buttons::bit(n) != 0;
        if let (Some((was, x0, y0)), Some((id, x, y))) = (self.finger, input.touch) {
            // A click moves the finger a little: it holds still then.
            if was == id && input.buttons & buttons::bit("touchpad") == 0 {
                self.shift((f32::from(x) - f32::from(x0)) / 130.0, (f32::from(y) - f32::from(y0)) / 150.0);
            }
        }
        self.finger = input.touch;
        let push = |v: u8| {
            let d = (f32::from(v) - 128.0) / 127.0;
            if d.abs() < 0.25 { 0.0 } else { d }
        };
        self.shift(push(input.sticks[2]) * 9.0 * dt, push(input.sticks[3]) * 6.0 * dt);
        for (b, dx, dy) in [("left", -1.0, 0.0), ("right", 1.0, 0.0), ("up", 0.0, -1.0), ("down", 0.0, 1.0)] {
            if pressed(b) {
                self.shift(dx, dy);
            }
        }
        // L2 takes the last spoken words back.
        if pressed("l2") && self.out.is_empty() && self.last > 0 {
            self.out.extend(std::iter::repeat_n('\u{8}', self.last));
            (self.last, self.apart) = (0, self.before);
        }
        if !self.out.is_empty() {
            self.typing = None;
            return self.writing(t);
        }
        let (col, row) = self.marked();
        let letter = if pressed("cross") || pressed("touchpad") {
            ROWS[row].chars().nth(col)
        } else if pressed("square") {
            Some('<')
        } else if pressed("triangle") {
            Some('_')
        } else if pressed("options") {
            Some('^')
        } else {
            None
        };
        if letter == Some('!') {
            self.dismiss();
            return Vec::new();
        }
        if let Some(c) = letter {
            // After letters of your own there is no telling where the spoken ones end.
            (self.last, self.apart) = (0, !matches!(c, '_' | '<' | '^') || (c == '<' && self.apart));
            self.typing = Some(((scan(c), false), t + PULSE));
        }
        if self.typing.is_some_and(|(_, until)| t >= until) {
            self.typing = None;
        }
        self.typing.map(|(k, _)| k).into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_the_marked_key() {
        let mut k = Keyboard::default();
        let press = |b: &str| Input { buttons: buttons::bit(b), ..Input::default() };
        assert_eq!(k.step(0.0, &Input::default(), true), []);
        // Starts on "t".
        assert_eq!(k.step(0.1, &press("cross"), true), [(0x14, false)]);
        assert_eq!(k.step(0.3, &Input::default(), true), []);
        k.step(0.4, &press("down"), true);
        k.step(0.5, &Input::default(), true);
        assert_eq!(k.step(0.6, &press("cross"), true), [(scan('g'), false)]);
        assert_eq!(scan('g'), 0x22);
        assert_eq!(k.step(0.8, &press("square"), true), [(0x0E, false)]);
        assert_eq!(k.step(0.9, &Input::default(), false), []);
        assert!(!k.open);
        // The key at the end of the top row closes it until it is asked for anew.
        k.step(1.0, &Input::default(), true);
        for n in 0..9 {
            let t = 1.1 + f64::from(n) * 0.1;
            k.step(t, &press(if n == 0 { "up" } else { "right" }), true);
            k.step(t + 0.05, &Input::default(), true);
        }
        assert_eq!(k.marked(), (10, 0));
        k.step(2.5, &press("cross"), true);
        k.step(2.6, &Input::default(), true);
        assert!(!k.open);
    }

    /// What a game would have in its box after these turns.
    fn box_after(k: &mut Keyboard, from: f64, secs: f64, input: &Input) -> String {
        box_with(k, from, secs, input, 0.004)
    }

    fn box_with(k: &mut Keyboard, from: f64, secs: f64, input: &Input, turn: f64) -> String {
        let (mut text, mut was, mut t) = (String::new(), Vec::new(), from);
        while t < from + secs {
            let keys = k.step(t, input, true);
            for key in keys.iter().filter(|key| **key != SHIFT && !was.contains(*key)) {
                let c = (0u8..128).map(char::from).find(|&c| code(c) == Some((key.0, keys.contains(&SHIFT)))).unwrap();
                if c == '\u{8}' { text.pop(); } else { text.push(c); }
            }
            was = keys;
            t += turn;
        }
        text
    }

    #[test]
    fn spoken_words_are_typed_and_taken_back() {
        let mut k = Keyboard::default();
        let idle = Input::default();
        k.step(0.0, &idle, true);
        k.write("Meet me at Baijini Point, 18:30? I'll wait!");
        assert_eq!(box_after(&mut k, 1.0, 3.0, &idle), "Meet me at Baijini Point, 18:30? I'll wait!", "double letters and Shift too");
        // More words come with a space between.
        k.write("ok");
        assert_eq!(box_after(&mut k, 5.0, 1.0, &idle), " ok");
        assert_eq!(k.spoken(), (true, false));
        k.step(6.1, &Input { buttons: buttons::bit("l2"), ..idle }, true);
        k.write("");
        let mut backs = 0;
        let mut was = false;
        for n in 0..200 {
            let down = k.step(6.2 + f64::from(n) * 0.004, &idle, true) == [(0x0E, false)];
            backs += usize::from(down && !was);
            was = down;
        }
        assert_eq!((backs, k.spoken()), (2, (false, false)));
        // A PC busy with the game: turns of any length, and no letter lost.
        for turn in [0.001, 0.015, 0.021, 0.036, 0.05, 0.2] {
            k.step(6.9, &idle, false);
            k.step(6.95, &idle, true);
            k.write("Hello 100 ship");
            assert_eq!(box_with(&mut k, 7.0, turn * 50.0 + 1.5, &idle, turn), "Hello 100 ship", "{turn}");
        }
        k.step(7.9, &idle, false);
        // Closing drops what is still on its way.
        k.write("never mind");
        k.step(8.0, &idle, false);
        k.step(8.1, &idle, true);
        assert_eq!(box_after(&mut k, 8.2, 1.0, &idle), "");
    }
}
