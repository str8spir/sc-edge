//! Voice commands and proximity chat through the controller's microphone.
//! The microphone is on only while you hold one of the two buttons. A voice command is one held press, one
//! phrase, one key: nothing is chained, repeated or started by the app on its own.

pub mod aloud;
pub mod commands;
pub mod dictate;
pub mod parakeet;
pub mod sound;
#[cfg(windows)]
pub mod speaker;
pub mod vosk;

use commands::{Command, Want};
use std::collections::HashMap;

/// The mic stays on this long after the command button is let go, for the end of the last word.
const TAIL: f64 = 0.3;
/// Shorter holds are a slip, not a command.
const SHORTEST: f64 = 0.35;
/// The longest one command is listened to: long enough to look for it in the list first.
const LONGEST: f64 = 12.0;
/// How long the list stays after an answer, with what it made of it.
const AFTER: f64 = 1.2;
/// An answer that takes longer than this is thrown away: the situation has moved on.
const STALE: f64 = 2.0;

/// What the voice page sets (pages/voice.toml).
#[derive(Clone, Debug)]
pub struct Options {
    pub commands: bool,
    pub prox: bool,
    /// Part of the name of the playback side of the virtual cable.
    pub device: String,
    /// Proximity voice volume in percent.
    pub gain: u32,
    /// How sure the recogniser must be, in percent.
    pub sure: u32,
    /// Commands switched off, and your own phrase for one, by command id.
    pub off: Vec<String>,
    pub phrases: HashMap<String, String>,
}

impl Default for Options {
    fn default() -> Self {
        Options { commands: true, prox: true, device: "CABLE Input".into(), gain: 100, sure: 70, off: Vec::new(), phrases: HashMap::new() }
    }
}

/// Speech to words. It must not make the caller wait.
pub trait Ears {
    fn start(&mut self, phrases: Vec<String>);
    /// 16 kHz mono.
    fn feed(&mut self, sound: Vec<i16>);
    fn finish(&mut self);
    /// The phrase heard and how sure (0 to 1), once ready.
    fn poll(&mut self) -> Option<(String, f32)>;
}

/// Where your voice goes for the game to hear it.
pub trait Mouth {
    /// 48 kHz mono.
    fn play(&mut self, sound: &[i16]);
    fn stop(&mut self);
}

#[derive(Default, Debug, PartialEq)]
pub struct Step {
    /// Whether the pad's microphone should be on now.
    pub listen: bool,
    /// Send this command's key, once, and which way it was meant.
    pub command: Option<(Command, Want)>,
    /// Lines for the log and the HUD chat.
    pub say: Vec<String>,
}

enum Taking {
    Nothing,
    /// The command button is down, or just let go.
    Command { since: f64, let_go: Option<f64>, offered: Vec<Command> },
    /// Waiting for the recogniser.
    Thinking { since: f64, offered: Vec<Command> },
    Prox,
}

/// What became of the last command said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// Its place in the list.
    Sent(usize),
    Unsure(usize),
    Nothing,
}

pub struct Voice {
    /// The list as last listened for, what became of it and when.
    list: Vec<Command>,
    verdict: Option<(f64, Verdict)>,
    table: Vec<Command>,
    taking: Taking,
    decoder: Option<sound::Decoder>,
    cmd_was: bool,
    mangled: (u32, u32),
    warned: bool,
}

impl Voice {
    pub fn new(table: Vec<Command>) -> Self {
        Voice { list: Vec::new(), verdict: None, table, taking: Taking::Nothing, decoder: None, cmd_was: false, mangled: (0, 0), warned: false }
    }

    /// Call every turn of the loop.
    /// `frames` are the 71-byte frames heard since last time; `fits` says whether a command is for where you are now.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        t: f64,
        o: &Options,
        prox_held: bool,
        cmd_held: bool,
        frames: &[u8],
        fits: impl Fn(&Command) -> bool,
        ears: Option<&mut dyn Ears>,
        mouth: Option<&mut dyn Mouth>,
    ) -> Step {
        let mut out = Step::default();
        let pressed = cmd_held && !self.cmd_was;
        self.cmd_was = cmd_held;
        let mut ears = ears;
        let mut mouth = mouth;

        // Proximity talk goes before a command: the game is already sending your voice.
        if prox_held && o.prox {
            if !matches!(self.taking, Taking::Prox) {
                if matches!(self.taking, Taking::Command { .. }) {
                    out.say.push("Voice command dropped: proximity voice is on.".into());
                }
                self.begin(48_000);
                self.taking = Taking::Prox;
                if mouth.is_none() {
                    out.say.push(format!("Proximity voice: no playback device with \"{}\" in its name, so the game hears nothing from the pad.", o.device));
                }
            }
        } else if matches!(self.taking, Taking::Prox) {
            if let Some(m) = mouth.as_deref_mut() {
                m.stop();
            }
            self.taking = Taking::Nothing;
        } else if pressed && o.commands {
            let offered = self.offered(o, &fits);
            (self.list, self.verdict) = (offered.clone(), None);
            match ears.as_deref_mut() {
                None => out.say.push("Voice commands: the speech files are missing. Get them on the settings' Start page.".into()),
                Some(_) if offered.is_empty() => out.say.push("No voice command works here.".into()),
                Some(e) => {
                    self.begin(16_000);
                    e.start(offered.iter().flat_map(|c| c.phrases().cloned()).collect());
                    self.taking = Taking::Command { since: t, let_go: None, offered };
                }
            }
        }

        // The sound that came in.
        let pcm = match (&self.taking, self.decoder.as_mut()) {
            (Taking::Prox | Taking::Command { .. }, Some(d)) => {
                let (pcm, good, bad) = d.decode(frames);
                self.mangled.0 += good;
                self.mangled.1 += bad;
                pcm
            }
            _ => Vec::new(),
        };
        if !self.warned && self.mangled.1 > 50 && self.mangled.1 > self.mangled.0 {
            self.warned = true;
            out.say.push("The pad's microphone arrives garbled. Stop reWASD's service (or remove reWASD) and restart the PC.".into());
        }

        match &mut self.taking {
            Taking::Prox => {
                if let (false, Some(m)) = (pcm.is_empty(), mouth) {
                    m.play(&sound::louder(&pcm, o.gain));
                }
                out.listen = true;
            }
            Taking::Command { since, let_go, offered } => {
                if let (false, Some(e)) = (pcm.is_empty(), ears.as_deref_mut()) {
                    e.feed(pcm);
                }
                if let_go.is_none() && (!cmd_held || t - *since >= LONGEST) {
                    *let_go = Some(t);
                }
                out.listen = true;
                if let Some(up) = *let_go {
                    if up - *since < SHORTEST {
                        self.taking = Taking::Nothing;
                        out.listen = false;
                    } else if t - up >= TAIL {
                        if let Some(e) = ears {
                            e.finish();
                        }
                        let offered = std::mem::take(offered);
                        self.taking = Taking::Thinking { since: t, offered };
                        out.listen = false;
                    }
                }
            }
            Taking::Thinking { since, offered } => {
                let heard = ears.and_then(|e| e.poll());
                if let Some((mut text, sure)) = heard {
                    // A breath at the end is sometimes taken for one more little word: "reject on". Where a command has
                    // no two ways, that says nothing.
                    if !offered.iter().any(|c| c.meant(&text).is_some()) {
                        if let Some((words, _)) = text.rsplit_once(' ').filter(|(w, _)| offered.iter().any(|c| c.on.is_none() && c.meant(w).is_some())) {
                            text = words.to_owned();
                        }
                    }
                    let at = offered.iter().position(|c| c.meant(&text).is_some());
                    let found = at.map(|i| &offered[i]);
                    let mut verdict = Verdict::Nothing;
                    match found {
                        // Looked at again: the situation may have changed while you spoke.
                        Some(c) if sure * 100.0 >= o.sure as f32 && fits(c) => {
                            let want = c.meant(&text).unwrap_or_default();
                            out.say.push(format!("Voice: {}", if want == Want::Change { &c.t } else { &text }));
                            out.command = Some((c.clone(), want));
                            verdict = Verdict::Sent(at.unwrap_or_default());
                        }
                        Some(c) if !fits(c) => out.say.push(format!("Voice: \"{}\" does not work here now.", c.t)),
                        Some(c) => {
                            out.say.push(format!("Voice: maybe \"{}\", not sure enough ({:.0}%).", c.t, sure * 100.0));
                            verdict = Verdict::Unsure(at.unwrap_or_default());
                        }
                        None => out.say.push("Voice: not understood.".into()),
                    }
                    self.verdict = Some((t, verdict));
                    self.taking = Taking::Nothing;
                } else if t - *since > STALE {
                    out.say.push("Voice: no answer in time, dropped.".into());
                    self.taking = Taking::Nothing;
                }
            }
            Taking::Nothing => {}
        }
        out
    }

    /// What can be said where you are, with your own words for it.
    pub fn offered(&self, o: &Options, fits: impl Fn(&Command) -> bool) -> Vec<Command> {
        self.table.iter().filter(|c| !o.off.contains(&c.id) && fits(c)).map(|c| commands::with_phrase(c, o.phrases.get(&c.id))).collect()
    }

    /// The list to show while it listens, thinks, and just after: with what it made of what you said.
    pub fn list(&self, t: f64) -> Option<(&[Command], Option<Verdict>)> {
        let after = self.verdict.filter(|v| t - v.0 < AFTER).map(|v| v.1);
        let busy = matches!(self.taking, Taking::Command { .. } | Taking::Thinking { .. });
        (!self.list.is_empty() && (busy || after.is_some())).then_some((&self.list, after))
    }

    fn begin(&mut self, rate: i32) {
        self.decoder = sound::Decoder::new(rate);
        self.mangled = (0, 0);
    }
}
