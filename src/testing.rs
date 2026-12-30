//! Test mode (a switch on the Logs page, or `--test`): writes down what was pressed and what went to the game, takes screenshots and
//! voice notes (Mute + Cross held) through the controller's microphone, and shows the talk in a window of its own. All of it stays in
//! `test\` in your folder.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::buttons::{self, Buttons};
use crate::map::Out;

/// Held this long, a note starts.
const HOLD: f64 = 0.35;
/// A shorter hold takes only a screenshot.
const TALK: f64 = 1.0;
/// How long the box of presses stays after the last one.
const PRESSES_STAY: f64 = 8.0;

/// What the note button asks for now.
#[derive(Debug, PartialEq)]
pub enum Act {
    None,
    /// Held long enough: take the picture, start the microphone.
    Start,
    /// Let go; `true` if held long enough to have said something.
    End(bool),
}

/// Cross held together with Mute. The game and the buttons get no Cross while Mute is held.
#[derive(Default)]
pub struct Chord {
    since: Option<f64>,
    noting: bool,
}

impl Chord {
    pub fn step(&mut self, t: f64, held: &mut Buttons) -> Act {
        let (mute, cross) = (buttons::bit("mute"), buttons::bit("cross"));
        let with_mute = *held & mute != 0;
        let down = with_mute && *held & cross != 0;
        if with_mute {
            *held &= !cross;
        }
        if down {
            let since = *self.since.get_or_insert(t);
            if !self.noting && t - since >= HOLD {
                self.noting = true;
                return Act::Start;
            }
        } else if let Some(since) = self.since.take() {
            if std::mem::take(&mut self.noting) {
                return Act::End(t - since >= TALK);
            }
        }
        Act::None
    }
}

pub struct Session {
    /// Gone with the test, which ends the copying of Game.log.
    _runs: Arc<()>,
    pub dir: PathBuf,
    events: File,
    start: Instant,
    notes: u32,
    voice: Option<(u32, Vec<u8>, f64)>,
    buttons: Buttons,
    out: Out,
    keys: Vec<u16>,
    /// The newest presses, the oldest first: the buttons and what went to the game for them.
    history: Vec<(Buttons, Vec<(String, u32)>)>,
    pressed_at: f64,
    /// What was said, by you (`true`) and in answer; and how often it changed.
    pub chat: Vec<(bool, String)>,
    pub chat_rev: u32,
    aloud: Vec<String>,
    said: (String, f64),
    reply: Option<SystemTime>,
    looked: f64,
    recent: Vec<String>,
}

fn unix() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

const PAD_NAMES: [(u16, &str); 14] = [
    (0x0001, "D-up"), (0x0002, "D-down"), (0x0004, "D-left"), (0x0008, "D-right"), (0x0010, "Start"), (0x0020, "Back"),
    (0x0040, "LS"), (0x0080, "RS"), (0x0100, "LB"), (0x0200, "RB"), (0x1000, "A"), (0x2000, "B"), (0x4000, "X"), (0x8000, "Y"),
];

/// What went out that was not out before, in words.
pub fn sent(before: &Out, now: &Out, key: impl Fn((u16, bool)) -> String) -> String {
    let mut words: Vec<String> = now.keys.iter().filter(|k| !before.keys.contains(k)).map(|&k| format!("key {}", key(k))).collect();
    for (bit, name) in [(1, "left click"), (2, "right click"), (4, "middle click")] {
        if now.mouse & bit != 0 && before.mouse & bit == 0 {
            words.push(name.into());
        }
    }
    if now.wheel != 0 {
        words.push(if now.wheel > 0 { "wheel up" } else { "wheel down" }.into());
    }
    let new = now.pad.buttons & !before.pad.buttons;
    words.extend(PAD_NAMES.iter().filter(|(b, _)| new & b != 0).map(|(_, n)| format!("pad {n}")));
    for (is, was, name) in [(now.pad.l2, before.pad.l2, "pad LT"), (now.pad.r2, before.pad.r2, "pad RT")] {
        if is > 48 && was <= 48 {
            words.push(name.into());
        }
    }
    words.join(", ")
}

impl Session {
    /// Starts a new folder, and copies what Game.log gains from now on into it.
    pub fn new(tests: &Path, game_log: Option<PathBuf>) -> Result<Self, String> {
        let dir = tests.join(format!("{}", unix() as u64));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{} cannot be made: {e}", dir.display()))?;
        let runs = Arc::new(());
        let mut events = File::create(dir.join("events.tsv")).map_err(|e| e.to_string())?;
        let _ = writeln!(events, "unix\tseconds\tkind\twhat");
        if let Some(log) = game_log {
            let copy = dir.join("game.log");
            let on = Arc::downgrade(&runs);
            std::thread::spawn(move || tail(&log, &copy, || on.strong_count() > 0));
        }
        Ok(Session {
            _runs: runs, dir, events, start: Instant::now(), notes: 0, voice: None, buttons: 0, out: Out::default(), keys: Vec::new(),
            history: Vec::new(), pressed_at: -PRESSES_STAY, chat: Vec::new(), aloud: Vec::new(), chat_rev: 0, said: (String::new(), 0.0), reply: None, looked: -1.0, recent: Vec::new(),
        })
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    pub fn event(&mut self, kind: &str, what: &str) {
        let line = format!("{:.3}\t{:.3}\t{kind}\t{}", unix(), self.now(), what.replace(['\t', '\n', '\r'], " "));
        let _ = writeln!(self.events, "{line}");
        self.recent.push(line);
        if self.recent.len() > 60 {
            self.recent.remove(0);
        }
    }

    /// The pad's buttons as they are, and what the game was sent for them.
    pub fn pressed(&mut self, held: Buttons, out: &Out, key: impl Fn((u16, bool)) -> String) {
        let new = held & !self.buttons;
        if held != self.buttons {
            self.event("pad", &if held == 0 { "-".into() } else { buttons::label(held) });
            self.buttons = held;
            // The sticks pushed to a side are not presses worth a place.
            let sticks = ["ls-up", "ls-down", "ls-left", "ls-right", "rs-up", "rs-down", "rs-left", "rs-right"].iter().fold(0, |a, n| a | buttons::bit(n));
            if new & !sticks != 0 {
                let set = held & !sticks;
                // A combination takes the place of its first button, if that did nothing by itself.
                if self.history.last().is_some_and(|(b, sent)| set & b == *b && sent.is_empty()) {
                    self.history.pop();
                }
                self.history.push((set, Vec::new()));
                self.pressed_at = self.now();
                if self.history.len() > 5 {
                    self.history.remove(0);
                }
            }
        }
        let words = sent(&self.out, out, key);
        if !words.is_empty() {
            self.event("sent", &words);
            if let Some((_, sent)) = self.history.last_mut() {
                // What repeats while the button stays down is counted, not listed again.
                for word in words.split(", ") {
                    match sent.iter_mut().find(|(w, _)| w == word) {
                        Some((_, n)) => *n += 1,
                        None => sent.push((word.to_owned(), 1)),
                    }
                }
            }
        }
        self.out = out.clone();
    }

    /// The newest presses in one line, each with what it was turned into.
    pub fn presses(&self) -> String {
        // The button held first reads first.
        let held_first = ["l1", "create", "options"].iter().fold(0, |a, n| a | buttons::bit(n));
        let named = move |b: Buttons| [b & held_first, b & !held_first].into_iter().filter(|s| *s != 0).map(buttons::label).collect::<Vec<_>>().join(" + ");
        let one = |(b, sent): &(Buttons, Vec<(String, u32)>)| {
            let sent = sent.iter().map(|(w, n)| if *n > 1 { format!("{w} x{n}") } else { w.clone() }).collect::<Vec<_>>().join(", ");
            format!("{} \u{2192} {}", named(*b), if sent.is_empty() { "nothing" } else { &sent })
        };
        let line = self.history.iter().map(one).collect::<Vec<_>>().join("   |   ");
        // The strip's font has no signs: they are spelled out.
        [('\u{2715}', "Cross"), ('\u{d7}', "Cross"), ('\u{25cb}', "Circle"), ('\u{25a1}', "Square"), ('\u{25b3}', "Triangle"), ('\u{2192}', ">")]
            .iter()
            .fold(line, |l, (sign, word)| l.replace(*sign, word))
    }

    fn say(&mut self, mine: bool, text: String) {
        if !mine {
            self.aloud.push(text.clone());
        }
        self.chat.push((mine, text));
        if self.chat.len() > 30 {
            self.chat.remove(0);
        }
        self.chat_rev += 1;
    }

    /// What came in since the last time this was asked, to be read aloud.
    pub fn take_aloud(&mut self) -> Vec<String> {
        std::mem::take(&mut self.aloud)
    }

    /// Keys down on the keyboard and mouse while the game is in front, the app's own among them.
    pub fn keyboard(&mut self, down: Vec<u16>, name: impl Fn(u16) -> String) {
        if down != self.keys {
            let words = down.iter().map(|&k| name(k)).collect::<Vec<_>>().join(" + ");
            self.event("keys", if words.is_empty() { "-" } else { &words });
            self.keys = down;
        }
    }

    /// A new note: the number its files go by.
    pub fn note(&mut self, state: &str) -> u32 {
        self.notes += 1;
        let n = self.notes;
        let text = format!("{state}\n\nwhat happened before:\n{}\n", self.recent.join("\n"));
        let _ = std::fs::write(self.dir.join(format!("note-{n:02}.txt")), text);
        self.event("note", &n.to_string());
        self.voice = Some((n, Vec::new(), self.now()));
        n
    }

    /// Gives a typed note its number. Its files come with `typed`.
    pub fn number(&mut self) -> u32 {
        self.notes += 1;
        self.notes
    }

    /// A typed note, or `None` if it was thrown away (its picture stays).
    pub fn typed(&mut self, n: u32, state: &str, text: Option<String>) {
        let word = match text {
            Some(text) => {
                let all = format!("typed: {text}\n\n{state}\n\nwhat happened before:\n{}\n", self.recent.join("\n"));
                let _ = std::fs::write(self.dir.join(format!("note-{n:02}.txt")), all);
                let word = format!("Note {n}: text saved");
                let _ = std::fs::write(self.dir.join(format!("note-{n:02}.done")), &word);
                self.event("note", &format!("{n} typed: {text}"));
                self.say(true, text);
                word
            }
            None => "Note thrown away".into(),
        };
        self.said = (word, self.now());
    }

    pub fn recording(&self) -> bool {
        self.voice.is_some()
    }

    /// Opus frames of 71 bytes from the pad.
    pub fn heard(&mut self, frames: Vec<u8>) {
        if let Some((_, all, _)) = &mut self.voice {
            all.extend(frames);
        }
    }

    /// The note is finished. Without a long enough hold only the picture and the text stay.
    pub fn done(&mut self, spoken: bool) {
        let Some((n, all, _)) = self.voice.take() else { return };
        let frames = all.len() / 71;
        // The microphone's frames start with this; something else there means they were changed on the way.
        let damaged = all.chunks_exact(71).filter(|f| f[0] != 0xD4).count();
        let word = if !spoken {
            format!("Note {n}: screenshot saved")
        } else if frames == 0 {
            format!("Note {n}: screenshot saved, NO SOUND from the mic")
        } else if damaged * 10 > frames {
            format!("Note {n}: SOUND DAMAGED - reWASD's service is in the way")
        } else {
            format!("Note {n}: saved, {:.0} s of voice", frames as f64 / 100.0)
        };
        if spoken && frames > 0 {
            let _ = std::fs::write(self.dir.join(format!("note-{n:02}.opus71")), &all);
        }
        // Written last: its arrival says the note is whole.
        let _ = std::fs::write(self.dir.join(format!("note-{n:02}.done")), &word);
        self.event("note-done", &word);
        if spoken {
            // For whoever cannot see the box.
            self.aloud.push(if damaged * 10 > frames { format!("Note {n}: the sound is damaged.") } else if frames == 0 { format!("Note {n}: no sound came from the microphone.") } else { format!("Note {n} saved.") });
            self.say(true, format!("(voice) {word}"));
        }
        self.said = (word, self.now());
    }

    /// The two small boxes now: a word on notes, and the newest presses. Each only while there is something.
    pub fn boxes(&mut self) -> (Option<String>, Option<String>) {
        let t = self.now();
        if t - self.looked > 0.5 {
            self.looked = t;
            // An answer written to test\reply.txt is shown here.
            let file = self.dir.parent().unwrap_or(&self.dir).join("reply.txt");
            let changed = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
            if changed != self.reply {
                // What was there before this run is old news.
                let new = changed.is_some_and(|c| c.elapsed().is_ok_and(|a| a < Duration::from_secs(30)));
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                if new && !text.trim().is_empty() {
                    self.say(false, text.trim().to_owned());
                }
                self.reply = changed;
            }
        }
        let alert = if let Some((n, _, since)) = &self.voice {
            Some(format!("REC note {n}: {:.0} s - let go when done", t - since))
        } else if t - self.said.1 < 8.0 && !self.said.0.is_empty() {
            Some(self.said.0.clone())
        } else {
            (t < 12.0).then(|| "TEST - note key: type a note  |  Mute + Cross: talk".into())
        };
        (alert, (t - self.pressed_at < PRESSES_STAY && !self.history.is_empty()).then(|| self.presses()))
    }
}

/// Breaks text into lines of at most `width` letters, at spaces.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

/// Copies what a growing file gains, also over a new start of the game.
fn tail(from: &Path, to: &Path, on: impl Fn() -> bool) {
    let mut at = std::fs::metadata(from).map(|m| m.len()).unwrap_or(0);
    let Ok(mut out) = File::create(to) else { return };
    while on() {
        if let Ok(mut f) = File::open(from) {
            let len = f.metadata().map(|m| m.len()).unwrap_or(0);
            if len < at {
                at = 0;
            }
            let mut more = Vec::new();
            if len > at && f.seek(SeekFrom::Start(at)).is_ok() && f.read_to_end(&mut more).is_ok() {
                at += more.len() as u64;
                let _ = out.write_all(&more);
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_and_cross_held_is_a_note() {
        let (mute, cross) = (buttons::bit("mute"), buttons::bit("cross"));
        let mut c = Chord::default();
        let mut step = |t: f64, held: Buttons| {
            let mut seen = held;
            (c.step(t, &mut seen), seen)
        };
        assert_eq!(step(0.0, mute), (Act::None, mute));
        assert_eq!(step(0.1, mute | cross), (Act::None, mute));
        assert_eq!(step(0.5, mute | cross), (Act::Start, mute));
        assert_eq!(step(2.0, mute), (Act::End(true), mute));
        assert_eq!(step(3.0, cross), (Act::None, cross));
    }

    #[test]
    fn words_for_what_was_sent() {
        let mut now = Out { keys: vec![(19, false)], mouse: 1, ..Out::default() };
        now.pad.buttons = 0x4000;
        assert_eq!(sent(&Out::default(), &now, |_| "R".into()), "key R, left click, pad X");
        assert_eq!(sent(&now, &now, |_| "R".into()), "");
    }

    #[test]
    fn presses_keep_what_they_were_turned_into() {
        let dir = std::env::temp_dir().join(format!("sc-edge-test-{}", std::process::id()));
        let mut s = Session::new(&dir, None).unwrap();
        let (l1, cross) = (buttons::bit("l1"), buttons::bit("cross"));
        s.pressed(l1, &Out::default(), |_| String::new());
        s.pressed(l1 | cross, &Out { mouse: 1, ..Out::default() }, |_| String::new());
        s.pressed(0, &Out::default(), |_| String::new());
        s.pressed(cross, &Out::default(), |_| String::new());
        assert_eq!(s.presses().matches('>').count(), 2);
        assert!(s.presses().starts_with("L1 + Cross"), "{}", s.presses());
        assert!(s.presses().contains("left click") && s.presses().ends_with("nothing"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn long_answers_are_broken() {
        assert_eq!(wrap("one two three\n\nfour", 7), ["one two", "three", "four"]);
    }
}
