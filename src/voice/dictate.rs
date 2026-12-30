//! Free typing: while the pad's keyboard is up, R1 held is speech, and what was said goes into the text box
//! as keys. Nothing is sent off by itself: Enter stays yours.

use super::sound;

/// The mic stays on this long after the button is let go, for the end of the last word.
const TAIL: f64 = 0.3;
const SHORTEST: f64 = 0.35;
/// The longest one go is listened to.
const LONGEST: f64 = 30.0;
/// The first go waits for the speech files to be read in.
const STALE: f64 = 20.0;
/// No chat line or search box takes more.
const MOST: usize = 250;

#[derive(Clone, Debug, PartialEq)]
pub enum Words {
    /// What it makes of it while you are still talking.
    SoFar(String),
    All(String),
}

/// Free speech to words. It must not make the caller wait.
pub trait Writer {
    fn begin(&mut self);
    /// 16 kHz mono.
    fn hear(&mut self, sound: Vec<i16>);
    fn end(&mut self);
    fn read(&mut self) -> Option<Words>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Now {
    #[default]
    Idle,
    Listening,
    Thinking,
}

#[derive(Default, Debug, PartialEq)]
pub struct Heard {
    /// Whether the pad's microphone should be on now.
    pub listen: bool,
    /// To be typed, once.
    pub text: Option<String>,
}

#[derive(Default)]
pub struct Dictate {
    now: Now,
    since: f64,
    let_go: Option<f64>,
    was: bool,
    decoder: Option<sound::Decoder>,
    /// What is on the keyboard's own line: the words so far, or what went wrong.
    line: String,
}

impl Dictate {
    pub fn now(&self) -> Now {
        self.now
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    /// Call every turn. `open`: the keyboard is up; `held`: its speech button is down.
    pub fn step(&mut self, t: f64, open: bool, held: bool, frames: &[u8], writer: Option<&mut dyn Writer>) -> Heard {
        let mut out = Heard::default();
        let pressed = held && !self.was;
        self.was = held;
        if !open {
            // The box may be gone: what was still being worked out goes nowhere.
            (self.now, self.decoder) = (Now::Idle, None);
            self.line.clear();
            return out;
        }
        let Some(writer) = writer else {
            if pressed {
                self.line = "needs its files: run \"Get dictation files.cmd\"".into();
            }
            return out;
        };
        if pressed && self.now == Now::Idle {
            (self.now, self.since, self.let_go, self.decoder) = (Now::Listening, t, None, sound::Decoder::new(16_000));
            self.line.clear();
            writer.begin();
        }
        while let Some(words) = writer.read() {
            match (self.now, words) {
                (Now::Idle, _) => {}
                (_, Words::SoFar(s)) => self.line = s,
                (Now::Thinking, Words::All(s)) => {
                    self.now = Now::Idle;
                    self.line = if s.is_empty() { "nothing understood".into() } else { String::new() };
                    out.text = Some(s).filter(|s| !s.is_empty());
                }
                // Of the time before.
                (Now::Listening, Words::All(_)) => {}
            }
        }
        match self.now {
            Now::Idle => {}
            Now::Listening => {
                if let Some(d) = self.decoder.as_mut() {
                    let (pcm, ..) = d.decode(frames);
                    if !pcm.is_empty() {
                        writer.hear(pcm);
                    }
                }
                if self.let_go.is_none() && (!held || t - self.since >= LONGEST) {
                    self.let_go = Some(t);
                }
                out.listen = true;
                if let Some(up) = self.let_go {
                    if up - self.since < SHORTEST {
                        (self.now, out.listen) = (Now::Idle, false);
                        self.line = "hold it while you talk".into();
                    } else if t - up >= TAIL {
                        writer.end();
                        (self.now, self.since, out.listen) = (Now::Thinking, t, false);
                    }
                }
            }
            Now::Thinking => {
                if t - self.since > STALE {
                    self.now = Now::Idle;
                    self.line = "no answer in time".into();
                }
            }
        }
        out
    }
}

/// The names the recogniser listens for, and what to write for what it still hears wrongly.
pub const NAMES: &str = include_str!("names.txt");

/// `yours`: names of your own, with commas between, each perhaps as "heard = written".
pub fn names(yours: &str) -> (Vec<String>, Vec<(String, String)>) {
    let (mut listen, mut fix) = (Vec::new(), Vec::new());
    for line in NAMES.lines().chain(yours.split([',', ';'])).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        match line.split_once('=') {
            Some((heard, written)) if !heard.trim().is_empty() && !written.trim().is_empty() => fix.push((heard.trim().to_lowercase(), written.trim().to_owned())),
            Some(_) => {}
            None => listen.push(line.to_owned()),
        }
    }
    // A name of your own comes after the built-in ones and has the last word.
    (listen, fix)
}

/// Whole words only, whatever their capitals.
fn replace(text: &str, heard: &str, written: &str) -> String {
    let (mut out, low) = (String::new(), text.to_ascii_lowercase());
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut from = 0;
    while let Some(at) = low[from..].find(heard).map(|i| i + from) {
        let end = at + heard.len();
        let whole = !word(low[..at].chars().next_back()) && !word(low[end..].chars().next());
        out += &text[from..at];
        out += if whole { written } else { &text[at..end] };
        from = end;
    }
    out + &text[from..]
}

/// What was heard, as it is to be typed. `search`: into a search box, which takes no full stop.
pub fn tidy(heard: &str, fix: &[(String, String)], search: bool) -> String {
    let mut s: String = heard.split_whitespace().collect::<Vec<_>>().join(" ");
    s = s.replace(['\u{2019}', '\u{2018}'], "'").replace(['\u{201c}', '\u{201d}'], "\"").replace(['\u{2013}', '\u{2014}'], "-");
    // Only what the keyboard's plain keys can write.
    s.retain(|c| crate::osk::code(c).is_some());
    for (heard, written) in fix.iter().filter(|f| f.0.is_ascii()) {
        s = replace(&s, heard, written);
    }
    if search {
        s = s.trim_end_matches(['.', ',', '?', '!']).to_owned();
    }
    // Letters, not bytes: a word of your own may have others in it than the plain ones.
    s.chars().take(MOST).collect::<String>().trim().to_owned()
}
