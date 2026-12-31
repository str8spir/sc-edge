//! Short clips of the game: start and stop, or the last half minute that was kept ready. The files stay on this PC,
//! in your Videos folder, each with a list of what you pressed beside it.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Instant;

use serde_json::json;

use crate::settings::Settings;

#[cfg(windows)]
pub mod film;
pub mod view;

use view::View;

/// Held this long, the button starts or stops a recording; let go sooner, it saves the last half minute.
const HOLD: f64 = 0.6;
/// What "save the last half minute" gives at least.
const BACK: f64 = 30.0;
/// One file of those kept ready. Whole ones only can be put together.
#[cfg(windows)]
const PART: f64 = 10.0;
const SAID: f64 = 4.0;
/// How many seconds a file may take to be finished when the app ends. It is a matter of one or two.
pub const FINISH: u64 = 120;
/// The switch that tries the recorder.
pub const TRY: &str = "--clip-test";
/// Presses remembered, enough for the longest clip anyone cuts by hand.
const PRESSES: usize = 20_000;

/// How to film: how high at most (0: as the screen), pictures a second, with sound or without.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub high: u32,
    pub fps: u32,
    pub sound: bool,
    /// What is seen in the headset instead of the screen, and how.
    pub view: Option<View>,
}

impl Set {
    /// `headset`: the game is in it now, and SteamVR has a picture of it.
    fn of(s: &Settings, headset: bool) -> Self {
        let n = |id: &str| s.number(id) as f32;
        let view = View { eye: usize::from(s.text("clips.vr_eye") != "left"), much: n("clips.vr_much") / 100.0, up: n("clips.vr_up") };
        let high = match s.text("clips.size").as_str() {
            "1080p" => 1080,
            "as-the-screen" => 0,
            _ => 1440,
        };
        Set { high, fps: s.text("clips.speed").parse().unwrap_or(60), sound: s.flag("clips.sound"), view: Some(view).filter(|_| headset && s.text("clips.vr") == "headset") }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Keep the last half minute ready from now on, or no longer.
    Keep(Option<Set>),
    Record(Set),
    Stop,
    /// Make a clip of the last half minute.
    Save,
    /// The app ends: close what is open, finish what is being saved, and nothing more.
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Recording,
    Keeping,
    Idle,
    /// Something for the log, and nothing more.
    Word(String),
    /// A finished clip: its file, when it began and how long it is; and what there is to say about it.
    Saved(PathBuf, Instant, f64, String),
    Failed(String),
    /// One clip was lost; the rest goes on.
    Lost(String),
}

/// Bits a second: enough for a dark game in motion, by the picture's height and speed.
pub fn bits(high: u32, fps: u32) -> u32 {
    let at_60 = match high {
        0..=1080 => 18_000_000,
        1081..=1440 => 30_000_000,
        _ => 55_000_000,
    };
    if fps > 30 { at_60 } else { at_60 / 5 * 3 }
}

/// Which of the parts kept go into the clips of the last `BACK` seconds: only those filmed in one go can be put together,
/// so there is a clip for each. `parts`: the go, and how many seconds ago it began and ended. A go of a moment is left
/// out where there is more.
pub fn goes(parts: &[(u32, f64, f64)]) -> Vec<Vec<usize>> {
    let mut all: Vec<Vec<usize>> = Vec::new();
    for (n, _) in parts.iter().enumerate().filter(|p| p.1 .2 < BACK) {
        match all.last_mut().filter(|g| parts[g[0]].0 == parts[n].0) {
            Some(g) => g.push(n),
            None => all.push(vec![n]),
        }
    }
    let long = |g: &Vec<usize>| g.iter().map(|n| parts[*n].1 - parts[*n].2).sum::<f64>();
    let most = all.iter().map(long).fold(0.0, f64::max);
    all.retain(|g| long(g) >= most.min(2.0));
    all
}

/// How many moments of silence belong before the sound that came, with so many written, come and due by now. A
/// silent PC gives none at all, and what does come is always a little late.
pub fn silence(heard: u64, came: u64, due: u64) -> u64 {
    const LATE: u64 = 7_200;
    let behind = due.saturating_sub(heard + came);
    match came {
        0 if behind > 3 * LATE => behind - 2 * LATE,
        0 => 0,
        _ if behind > LATE => behind,
        _ => 0,
    }
}

type Work = fn(Receiver<Ask>, Sender<Told>, PathBuf);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Now {
    #[default]
    Off,
    Keeping,
    /// Since when.
    Recording(f64),
}

#[derive(Debug, Default, PartialEq)]
pub struct Step {
    /// Something was started, stopped or saved: a tick on the pad says so.
    pub tick: bool,
}

pub struct Clips {
    folder: PathBuf,
    work: Work,
    line: Option<(Sender<Ask>, Receiver<Told>)>,
    now: Now,
    keeping: Option<Set>,
    /// After a failure, when to try again.
    again: f64,
    /// The button, since when it is down; done with once it has done something.
    down: Option<f64>,
    done: bool,
    keys: [bool; 2],
    said: Option<(f64, String)>,
    presses: VecDeque<(Instant, String, String)>,
    /// What saves itself: when, what it is of, and how many there were since the start.
    due: Option<(f64, &'static str)>,
    autos: u32,
    listed: f64,
    files: Vec<serde_json::Value>,
}

/// `Videos\SC Edge`, or the folder you named.
pub fn folder(s: &Settings) -> PathBuf {
    let own = s.text("clips.folder");
    if !own.trim().is_empty() {
        return PathBuf::from(own.trim());
    }
    videos().join("SC Edge")
}

#[cfg(windows)]
fn videos() -> PathBuf {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath};
    let mut path = std::ptr::null_mut();
    // SAFETY: Windows gives a null-ended text, read before it is given back.
    unsafe {
        let ok = SHGetKnownFolderPath(&FOLDERID_Videos, 0, std::ptr::null_mut(), &mut path) == 0 && !path.is_null();
        let found = ok.then(|| {
            let n = (0..).take_while(|&i| *path.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(path, n)))
        });
        CoTaskMemFree(path.cast());
        found.unwrap_or_else(std::env::temp_dir)
    }
}

#[cfg(not(windows))]
fn videos() -> PathBuf {
    std::env::temp_dir()
}

#[cfg(not(windows))]
fn work(asks: Receiver<Ask>, told: Sender<Told>, _: PathBuf) {
    for ask in asks {
        let _ = told.send(if matches!(ask, Ask::Keep(None)) { Told::Idle } else { Told::Failed("clips need Windows".into()) });
    }
}

#[cfg(windows)]
use here::work;

impl Clips {
    pub fn new(folder: PathBuf) -> Self {
        Self::with(folder, work)
    }

    fn with(folder: PathBuf, work: Work) -> Self {
        Clips { folder, work, line: None, now: Now::Off, keeping: None, again: f64::MIN, down: None, done: false, keys: [false; 2], said: None, presses: VecDeque::new(), due: None, autos: 0, listed: f64::MIN, files: Vec::new() }
    }

    fn ask(&mut self, ask: Ask) {
        // Its thread is there from the first need on, and again after it had to give up.
        if self.line.as_ref().is_none_or(|l| l.0.send(ask.clone()).is_err()) {
            let (to, asks) = std::sync::mpsc::channel();
            let (tell, from) = std::sync::mpsc::channel();
            let (work, folder) = (self.work, self.folder.clone());
            std::thread::spawn(move || work(asks, tell, folder));
            let _ = to.send(ask);
            self.line = Some((to, from));
        }
    }

    fn say(&mut self, t: f64, words: impl Into<String>) {
        self.said = Some((t + SAID, words.into()));
    }

    fn record(&mut self, t: f64, set: Set) {
        if matches!(self.now, Now::Recording(_)) {
            self.ask(Ask::Stop);
            self.say(t, "Recording ended, saving");
        } else {
            self.ask(Ask::Record(set));
        }
    }

    fn save(&mut self, t: f64) {
        match self.now {
            Now::Keeping => {
                self.ask(Ask::Save);
                self.say(t, "Saving the last 30 seconds");
            }
            Now::Recording(_) => self.say(t, "Recording already: hold to end it"),
            Now::Off => self.say(t, "The last 30 seconds are not kept: settings, page Clips"),
        }
    }

    /// Something worth a clip has just happened: it is saved `after` seconds, so that its end is in it.
    pub fn moment(&mut self, t: f64, what: &'static str, after: f64) {
        // The later one has both in it.
        self.due = Some((t + after, what));
    }

    fn by_itself(&mut self, t: f64, most: u32) -> bool {
        let Some((_, what)) = self.due.take_if(|d| t >= d.0) else { return false };
        if self.now != Now::Keeping || self.autos >= most {
            return false;
        }
        self.autos += 1;
        self.ask(Ask::Save);
        self.say(t, format!("Saving a clip: {what}"));
        true
    }

    /// What was pressed and what went to the game for it, for the list beside the clip.
    pub fn pressed(&mut self, buttons: String, sent: String) {
        if self.now == Now::Off || (buttons.is_empty() && sent.is_empty()) {
            return;
        }
        if self.presses.len() == PRESSES {
            self.presses.pop_front();
        }
        self.presses.push_back((Instant::now(), buttons, sent));
    }

    /// `button`: the clip button is down. `keys`: those for recording and for saving are. `game`: the game runs.
    /// `headset`: in the headset, with a picture of it to be had.
    pub fn step(&mut self, t: f64, s: &Settings, button: bool, keys: [bool; 2], game: bool, headset: bool, note: &mut dyn FnMut(&str)) -> Step {
        let mut step = Step::default();
        let set = Set::of(s, headset);
        let wanted = Some(set).filter(|_| s.flag("clips.keep") && game);
        if wanted != self.keeping && t >= self.again {
            self.keeping = wanted;
            self.ask(Ask::Keep(wanted));
        }
        let was = std::mem::replace(&mut self.keys, keys);
        let mut wish = (keys[0] && !was[0], keys[1] && !was[1]);
        match (button, self.down) {
            (true, None) => (self.down, self.done) = (Some(t), false),
            (true, Some(since)) if !self.done && t - since >= HOLD => (self.done, wish.0) = (true, true),
            (false, Some(_)) => {
                self.down = None;
                wish.1 |= !self.done;
            }
            _ => {}
        }
        for c in s.commands("clips") {
            match (c.name.as_str(), c.row) {
                ("record", _) => wish.0 = true,
                ("save", _) => wish.1 = true,
                ("open", None) => crate::desk::show(&self.folder),
                // Only what is listed, so that nothing else can be opened from the window.
                (name @ ("play" | "show"), Some(file)) if self.files.iter().any(|f| f["name"] == file.as_str()) => {
                    let path = self.folder.join(file);
                    if name == "play" { crate::desk::play(&path) } else { crate::desk::show(&path) }
                }
                _ => {}
            }
        }
        if wish.0 {
            self.record(t, set);
        } else if wish.1 {
            self.save(t);
        }
        step.tick |= wish.0 || wish.1;
        // Nobody pressed for it, so nothing ticks.
        self.by_itself(t, s.number("clips.auto_most") as u32);
        while let Some(told) = self.line.as_ref().and_then(|l| l.1.try_recv().ok()) {
            let lost = matches!(told, Told::Lost(_));
            match told {
                Told::Recording => {
                    self.now = Now::Recording(t);
                    self.say(t, "Recording");
                    note("Clips: recording.");
                }
                Told::Keeping => {
                    self.now = Now::Keeping;
                    note("Clips: the last 30 seconds are kept ready.");
                }
                Told::Idle => self.now = Now::Off,
                Told::Word(words) => note(&format!("Clips: {words}")),
                Told::Saved(path, began, long, words) => {
                    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    self.write_list(s, &path, began, long, note);
                    self.say(t, format!("Clip saved, {long:.0} s"));
                    note(&format!("Clip saved: {name}, {words}"));
                    (step.tick, self.listed) = (true, f64::MIN);
                }
                Told::Failed(why) | Told::Lost(why) => {
                    if !lost {
                        // The keeping ended with it: a changed screen, say. It is begun anew in a while.
                        (self.now, self.keeping, self.again) = (Now::Off, None, t + 30.0);
                    }
                    self.say(t, "No clip: see the Logs page");
                    note(&format!("WARNING: no clip: {why}"));
                }
            }
        }
        if t - self.listed > 10.0 {
            (self.listed, self.files) = (t, listed(&self.folder));
        }
        step
    }

    fn write_list(&self, s: &Settings, path: &Path, began: Instant, long: f64, note: &mut dyn FnMut(&str)) {
        if s.flag("clips.presses") {
            let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            if let Err(e) = std::fs::write(path.with_extension("txt"), self.list(&name, began, long)) {
                note(&format!("Clips: the list of presses could not be written: {e}"));
            }
        }
    }

    fn list(&self, name: &str, began: Instant, long: f64) -> String {
        let mut text = format!("{name}\r\nseconds\tyour buttons\twhat the game got\r\n");
        for (at, buttons, sent) in &self.presses {
            let t = at.saturating_duration_since(began).as_secs_f64();
            if *at >= began && t <= long {
                text += &format!("{t:.2}\t{buttons}\t{sent}\r\n");
            }
        }
        text
    }

    /// Words for the HUD: what was just done.
    pub fn said(&self, t: f64) -> Option<&str> {
        self.said.as_ref().filter(|s| t < s.0).map(|s| s.1.as_str())
    }

    /// Words for the HUD's status line, while recording.
    pub fn mark(&self, t: f64) -> Option<String> {
        let Now::Recording(since) = self.now else { return None };
        let s = (t - since) as u32;
        Some(format!("REC {}:{:02}", s / 60, s % 60))
    }

    pub fn filming(&self) -> bool {
        self.now != Now::Off
    }

    pub fn status(&self, t: f64) -> serde_json::Value {
        let now = match self.now {
            Now::Off => "off",
            Now::Keeping => "keeping",
            Now::Recording(_) => "recording",
        };
        json!({ "now": now, "mark": self.mark(t), "said": self.said(t), "folder": self.folder.display().to_string(), "files": self.files })
    }

    /// Has what is under way ended. `finish` waits for it.
    pub fn end(&mut self) {
        if let Some((to, _)) = &self.line {
            let _ = to.send(Ask::End);
        }
    }

    /// Waits for the files, as without its end no player can read one.
    pub fn finish(&mut self, s: &Settings, note: &mut dyn FnMut(&str)) {
        let Some((to, from)) = self.line.take() else { return };
        drop(to);
        let until = Instant::now() + std::time::Duration::from_secs(FINISH);
        loop {
            match from.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Told::Saved(path, began, long, words)) => {
                    self.write_list(s, &path, began, long, note);
                    note(&format!("Clip saved: {}, {words}", path.display()));
                }
                Ok(Told::Failed(why) | Told::Lost(why)) => note(&format!("WARNING: no clip: {why}")),
                Ok(_) => {}
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => return note("WARNING: the clip was not finished in time and may not play."),
            }
        }
    }
}

/// `--clip-test`: films the screen for half a minute both ways, and the headset if SteamVR runs and SC Edge does not, and
/// writes into a log of its own how that went. The clips go into the tests' folder.
pub fn trial(home: &crate::home::Home) {
    let Ok((path, file)) = home.new_log() else { return };
    let log = std::sync::Arc::new(crate::journal::Journal::to(path, file));
    log.catch_faults();
    log.say(&format!("SC Edge {}: trying the clip recorder.", env!("CARGO_PKG_VERSION")));
    let (to, asks) = std::sync::mpsc::channel();
    let (tell, from) = std::sync::mpsc::channel();
    let folder = home.tests().join("clips");
    std::thread::spawn(move || work(asks, tell, folder));
    let headset = crate::headset::Headset::new(crate::headset::Options { kneeboard: false, ..Default::default() });
    let words = log.clone();
    headset.start(move |s| words.say(s));
    let set = Set { high: 1440, fps: 60, sound: true, view: None };
    // What is said within so many seconds; true once a clip is there or it failed.
    let hear = |secs: u64| {
        let until = Instant::now() + std::time::Duration::from_secs(secs);
        while let Ok(told) = from.recv_timeout(until.saturating_duration_since(Instant::now())) {
            log.say(&match &told {
                Told::Saved(path, _, _, words) => format!("Clip: {}, {words}", path.display()),
                other => format!("{other:?}"),
            });
            if matches!(told, Told::Saved(..) | Told::Failed(_) | Told::Lost(_)) {
                return true;
            }
        }
        false
    };
    let mut tries = vec![(Ask::Keep(Some(set)), 23, Ask::Save), (Ask::Record(Set { high: 1080, fps: 30, ..set }), 5, Ask::Stop)];
    // By now it is there if SteamVR is, as the first two take half a minute.
    let view = Some(View { eye: 1, much: 1.0, up: 0.0 });
    tries.push((Ask::Record(Set { view, ..set }), 8, Ask::Stop));
    for (begin, long, end) in tries {
        if matches!(begin, Ask::Record(Set { view: Some(_), .. })) && !headset.filmable() {
            log.say("No SteamVR, or SC Edge has it: the headset is not tried.");
            continue;
        }
        log.say(&format!("{begin:?}"));
        let _ = to.send(begin);
        if !hear(long) {
            log.say(&format!("{end:?}"));
            let _ = to.send(end);
            if !hear(20) {
                log.say("WARNING: no word from it for 20 seconds.");
            }
        }
        let _ = to.send(Ask::Keep(None));
    }
    log.say("Done.");
}

/// The newest clips, for the settings window.
fn listed(folder: &Path) -> Vec<serde_json::Value> {
    let mut all = crate::home::named(folder, ".mp4");
    all.reverse();
    all.iter()
        .take(20)
        .filter_map(|p| Some(json!({ "name": p.file_name()?.to_string_lossy(), "mb": std::fs::metadata(p).ok()?.len() / 1_000_000, "presses": p.with_extension("txt").is_file() })))
        .collect()
}

#[cfg(windows)]
mod here {
    use super::film::{self, Ears, Eyes, Film};
    use super::view::Pace;
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::Duration;

    /// A file of those kept ready, gone with the last one who needs it.
    struct Part {
        path: PathBuf,
        /// Filmed in one go with those of the same number.
        go: u32,
        began: Instant,
        ended: Instant,
        /// Writes the file's end on a thread of its own, as that takes a while.
        closing: Mutex<Option<JoinHandle<bool>>>,
    }

    impl Part {
        fn of(film: Film, go: u32) -> Arc<Self> {
            let (path, began) = (film.path.clone(), film.began);
            let closing = std::thread::spawn(move || film::begin().is_ok() && film.close().is_ok());
            Arc::new(Part { path, go, began, ended: Instant::now(), closing: Mutex::new(Some(closing)) })
        }

        fn wait(&self) {
            if let Some(c) = self.closing.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = c.join();
            }
        }
    }

    impl Drop for Part {
        fn drop(&mut self) {
            self.wait();
            let _ = std::fs::remove_file(&self.path);
        }
    }

    /// The camera while it runs.
    struct Camera {
        set: Set,
        eyes: Eyes,
        pace: Pace,
        since: Instant,
        /// How many pictures were left out in all.
        missed: u32,
        /// None without a playback device, and since when.
        ears: Option<Ears>,
        deaf: Instant,
        /// The files have sound: all or none, as only like ones can be put together.
        sound: bool,
        film: Film,
        heard: Vec<u8>,
        _hurry: Hurry,
    }

    /// This app's work goes first on the graphics card for as long as this is there.
    struct Hurry;

    impl Hurry {
        fn on() -> (Self, &'static str) {
            (Hurry, film::hurry(true))
        }
    }

    /// Nothing is filmed any more: the game has the graphics card to itself again.
    impl Drop for Hurry {
        fn drop(&mut self) {
            film::hurry(false);
        }
    }

    impl Camera {
        fn start(set: Set, path: &Path, tell: &Sender<Told>) -> windows::core::Result<Self> {
            // SAFETY: a plain question.
            let window = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize;
            let eyes = Eyes::open(window, &set, |s| drop(tell.send(Told::Word(s))))?;
            let (hurry, granted) = Hurry::on();
            let _ = tell.send(Told::Word(format!("filming {}. Its turn on the graphics card: {granted}.", eyes.what())));
            // Without a playback device the clip is silent.
            let ears = if set.sound { Ears::open().ok() } else { None };
            let film = Film::open(path, &eyes, &set, ears.is_some())?;
            Ok(Camera { set, eyes, pace: Pace::new(set.fps), since: Instant::now(), missed: 0, sound: ears.is_some(), ears, deaf: Instant::now(), film, heard: Vec::new(), _hurry: hurry })
        }

        /// One turn: a picture if there is one, and the sound.
        fn turn(&mut self) -> windows::core::Result<()> {
            let rate = self.pace.rate();
            let left = self.film.left(rate);
            if left > 0.0 {
                // No picture is fetched that is not used: each costs the game a little of the graphics card.
                std::thread::sleep(Duration::from_secs_f64(left.min(0.005)));
            } else {
                let new = self.eyes.look(Duration::from_millis(5))?;
                self.film.picture(&mut self.eyes, new, rate)?;
            }
            self.missed += std::mem::take(&mut self.film.missed);
            self.pace.step(self.since.elapsed().as_secs_f64(), self.missed);
            // A headset pulled out is no reason to stop: silence, until there is something to listen to again.
            if self.ears.as_ref().is_some_and(|e| e.listen(&mut self.heard).is_err()) {
                (self.ears, self.deaf) = (None, Instant::now());
            } else if self.sound && self.ears.is_none() && self.deaf.elapsed() > Duration::from_secs(2) {
                (self.ears, self.deaf) = (Ears::open().ok(), Instant::now());
            }
            self.film.sound(&mut self.heard)
        }

        /// Goes on in a new file and gives back the one so far.
        fn next(&mut self, path: &Path) -> windows::core::Result<Film> {
            let film = Film::open(path, &self.eyes, &self.set, self.sound)?;
            Ok(std::mem::replace(&mut self.film, film))
        }
    }

    /// `missed`: how many pictures were left out, and how many a second the graphics card kept up with in the end.
    fn told_of(path: PathBuf, began: Instant, tell: &Sender<Told>, missed: Option<(u32, f64)>) {
        let size = std::fs::metadata(&path).map_or(0, |m| m.len()) / 1_000_000;
        let _ = tell.send(match film::check(&path) {
            Ok((long, pictures, sound)) => Told::Saved(path, began, long, format!("{long:.1} s, {pictures} pictures{}, {}, {size} MB", missed.filter(|m| m.0 > 0).map_or_else(String::new, |(n, rate)| format!(" ({n} left out, {rate:.0} a second at the end)")), if sound { "with sound" } else { "no sound" })),
            Err(e) => Told::Lost(format!("{} was written but cannot be read back: {e}", path.display())),
        });
    }

    pub fn work(asks: Receiver<Ask>, tell: Sender<Told>, folder: PathBuf) {
        if let Err(e) = film::begin() {
            let _ = tell.send(Told::Failed(format!("Windows' video part did not start: {e}")));
            return;
        }
        let parts = std::env::temp_dir().join(if crate::desk::has(TRY) { "sc-edge-clip-test" } else { "sc-edge-clips" });
        // Left over from a run that was cut off.
        for old in crate::home::named(&parts, ".mp4") {
            let _ = std::fs::remove_file(old);
        }
        let failed = |e: windows::core::Error| {
            let _ = tell.send(Told::Failed(format!("{}: {e}", film::at())));
        };
        let (mut keep, mut camera, mut recording) = (None::<Set>, None::<Camera>, false);
        let mut kept: VecDeque<Arc<Part>> = VecDeque::new();
        let mut saving: Vec<JoinHandle<()>> = Vec::new();
        let (mut count, mut go) = (0u32, 0u32);
        let mut part = || {
            count += 1;
            parts.join(format!("{count:06}.mp4"))
        };
        loop {
            // Asleep while there is nothing to film.
            let ask = if camera.is_some() { asks.try_recv() } else { asks.recv().map_err(|_| std::sync::mpsc::TryRecvError::Disconnected) };
            match ask {
                Ok(Ask::Keep(set)) => {
                    keep = set;
                    if !recording {
                        // From the screen to the headset, say: what there is stays for a clip of its own.
                        kept.extend(camera.take().map(|c| Part::of(c.film, go)));
                        if keep.is_none() {
                            kept.clear();
                        }
                    }
                }
                // One already: a second press came while the first was still being seen to.
                Ok(Ask::Record(_)) if recording => {}
                Ok(Ask::Record(set)) => {
                    (camera, kept) = (None, VecDeque::new());
                    let path = folder.join(format!("{}.mp4", crate::home::stamp()));
                    match std::fs::create_dir_all(&folder).map_err(windows::core::Error::from).and_then(|()| Camera::start(set, &path, &tell)) {
                        Ok(c) => {
                            (camera, recording) = (Some(c), true);
                            let _ = tell.send(Told::Recording);
                        }
                        Err(e) => failed(e),
                    }
                }
                Ok(Ask::Stop) if recording => {
                    recording = false;
                    if let Some(c) = camera.take() {
                        let (began, missed) = (c.film.began, Some((c.missed, c.pace.rate())));
                        match c.film.close() {
                            Ok(path) => told_of(path, began, &tell, missed),
                            Err(e) => failed(e),
                        }
                    }
                    let _ = tell.send(Told::Idle);
                }
                Ok(Ask::Save) if !recording => {
                    if let Some(c) = &mut camera {
                        match c.next(&part()) {
                            Ok(film) => kept.push_back(Part::of(film, go)),
                            Err(e) => {
                                failed(e);
                                (camera, keep) = (None, None);
                                continue;
                            }
                        }
                    }
                    let ages: Vec<(u32, f64, f64)> = kept.iter().map(|p| (p.go, p.began.elapsed().as_secs_f64(), p.ended.elapsed().as_secs_f64())).collect();
                    saving.retain(|s| !s.is_finished());
                    let (all, stamp) = (goes(&ages), crate::home::stamp());
                    for (n, these) in all.iter().enumerate() {
                        let these: Vec<Arc<Part>> = these.iter().map(|n| kept[*n].clone()).collect();
                        let name = if all.len() > 1 { format!("{stamp} (last 30 s, {} of {}).mp4", n + 1, all.len()) } else { format!("{stamp} (last 30 s).mp4") };
                        let (tell, folder) = (tell.clone(), folder.clone());
                        saving.push(std::thread::spawn(move || {
                            let Some(began) = these.first().map(|p| p.began) else { return };
                            these.iter().for_each(|p| p.wait());
                            let path = folder.join(name);
                            let files: Vec<PathBuf> = these.iter().map(|p| p.path.clone()).collect();
                            let done = film::begin().and_then(|()| Ok(std::fs::create_dir_all(&folder)?)).and_then(|()| film::join(&files, &path));
                            match done {
                                Ok(()) => told_of(path, began, &tell, None),
                                Err(e) => {
                                    let _ = std::fs::remove_file(&path);
                                    let _ = tell.send(Told::Lost(format!("the parts could not be put together: {e}")));
                                }
                            }
                        }));
                    }
                }
                Ok(Ask::End) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if let Some(c) = camera.take().filter(|_| recording) {
                        let (began, long) = (c.film.began, c.film.long());
                        match c.film.close() {
                            // Not read back, which would take its time.
                            Ok(path) => drop(tell.send(Told::Saved(path, began, long, format!("{long:.1} s, ended with the app")))),
                            Err(e) => failed(e),
                        }
                    }
                    saving.into_iter().for_each(|s| drop(s.join()));
                    return;
                }
                Ok(_) | Err(_) => {}
            }
            if camera.is_none() && !recording {
                if let Some(set) = keep {
                    match std::fs::create_dir_all(&parts).map_err(windows::core::Error::from).and_then(|()| Camera::start(set, &part(), &tell)) {
                        Ok(c) => {
                            (camera, go) = (Some(c), go + 1);
                            let _ = tell.send(Told::Keeping);
                        }
                        Err(e) => {
                            keep = None;
                            failed(e);
                        }
                    }
                } else {
                    let _ = tell.send(Told::Idle);
                }
            }
            let Some(c) = &mut camera else { continue };
            let mut turned = c.turn();
            if turned.is_ok() && !recording && c.film.long() >= PART {
                turned = c.next(&part()).map(|film| {
                    kept.push_back(Part::of(film, go));
                    while kept.front().is_some_and(|p| p.ended.elapsed().as_secs_f64() > BACK + 1.0) {
                        kept.pop_front();
                    }
                });
            }
            if let Err(e) = turned {
                // What there is of a recording is kept.
                let c = camera.take().expect("it was there");
                let (began, missed) = (c.film.began, Some((c.missed, c.pace.rate())));
                let gone = c.eyes.gone();
                if !recording {
                    kept.push_back(Part::of(c.film, go));
                } else if let Ok(path) = c.film.close() {
                    told_of(path, began, &tell, missed);
                }
                recording = false;
                if gone {
                    // Nothing went wrong: the clip is there, and what is kept ready goes on with the screen.
                    let _ = tell.send(Told::Word(format!("{}.", e.message())));
                    let _ = tell.send(Told::Idle);
                } else {
                    keep = None;
                    failed(e);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_filled_up_and_sound_is_not_pushed_about() {
        // Sound that comes on time, a little late as always.
        assert_eq!(silence(48_000, 480, 49_000), 0);
        // Nothing for two seconds: filled up to a little before now; then sound again.
        let gap = silence(48_000, 0, 144_000);
        assert!(gap > 80_000 && gap < 96_000);
        assert_eq!(silence(48_000 + gap, 480, 144_700), 144_700 - 48_480 - gap);
        assert_eq!(silence(50_000, 0, 51_000), 0, "a short wait is no silence");
        assert_eq!(silence(60_000, 480, 50_000), 0, "ahead: never cut");
    }

    #[test]
    fn what_was_filmed_in_one_go_makes_one_clip() {
        // The headset for a while, then SteamVR closed and the screen went on.
        let parts = [(1, 45.0, 35.0), (1, 35.0, 25.0), (1, 25.0, 18.0), (2, 17.0, 7.0), (2, 7.0, 0.0)];
        assert_eq!(goes(&parts), [vec![1, 2], vec![3, 4]]);
        // Saved right after: a second of the screen is no clip.
        assert_eq!(goes(&[(1, 21.0, 11.0), (1, 11.0, 1.0), (2, 1.0, 0.0)]), [vec![0, 1]]);
        assert_eq!(goes(&[(1, 0.8, 0.0)]), [vec![0]], "but where there is no more, it is");
        assert!(goes(&[]).is_empty());
    }

    #[test]
    fn faster_and_larger_takes_more() {
        assert!(bits(1080, 30) < bits(1080, 60) && bits(1080, 60) < bits(1440, 60) && bits(1440, 60) < bits(2160, 60));
    }

    fn settings(name: &str) -> (Settings, PathBuf) {
        let dir = std::env::temp_dir().join(format!("sc-clips-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        (Settings::open(&crate::home::pages(Path::new("")), &dir.join("settings"), |e| panic!("{e}")), dir)
    }

    #[test]
    fn quitting_in_the_middle_keeps_the_clip_and_its_list() {
        let (s, dir) = settings("quit");
        // Takes its time over the end, as a long film does.
        fn slow(asks: Receiver<Ask>, told: Sender<Told>, folder: PathBuf) {
            let began = Instant::now();
            for ask in asks {
                match ask {
                    Ask::Record(_) => told.send(Told::Recording).unwrap(),
                    Ask::End => {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                        let path = folder.join("q.mp4");
                        std::fs::write(&path, "film").unwrap();
                        return told.send(Told::Saved(path, began, 9.0, "9 s".into())).unwrap();
                    }
                    _ => {}
                }
            }
        }
        let mut c = Clips::with(dir.clone(), slow);
        let mut said = Vec::new();
        c.step(0.0, &s, false, [true, false], true, false, &mut |_| {});
        std::thread::sleep(std::time::Duration::from_millis(50));
        c.step(0.1, &s, false, [false; 2], true, false, &mut |_| {});
        assert!(c.filming());
        c.pressed("Circle".into(), "pad B".into());
        c.end();
        c.finish(&s, &mut |w| said.push(w.to_owned()));
        assert!(std::fs::read_to_string(dir.join("q.txt")).unwrap().contains("\tCircle\tpad B"), "{said:?}");
        assert!(said[0].starts_with("Clip saved") && said.len() == 1, "{said:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Does at once what it is asked, and writes a file for each clip.
    fn stand_in(asks: Receiver<Ask>, told: Sender<Told>, folder: PathBuf) {
        let mut keep = false;
        let began = Instant::now();
        for ask in asks {
            let _ = match ask {
                Ask::Keep(set) => {
                    keep = set.is_some();
                    told.send(if keep { Told::Keeping } else { Told::Idle })
                }
                Ask::Record(_) => told.send(Told::Recording),
                Ask::End => return,
                Ask::Stop | Ask::Save => {
                    let path = folder.join(if ask == Ask::Save { "b (last 30 s).mp4" } else { "a.mp4" });
                    std::fs::write(&path, "film").unwrap();
                    let _ = told.send(Told::Saved(path, began, 31.0, "31 s".into()));
                    told.send(if keep { Told::Keeping } else { Told::Idle })
                }
            };
        }
    }

    #[test]
    fn hold_records_and_a_tap_saves() {
        let (s, dir) = settings("hold");
        let mut c = Clips::with(dir.clone(), stand_in);
        let mut log = Vec::new();
        let mut t = 0.0;
        let mut turn = |c: &mut Clips, s: &Settings, button: bool, secs: f64| {
            let mut ticks = 0;
            for _ in 0..(secs / 0.05) as u32 {
                t += 0.05;
                ticks += u32::from(c.step(t, s, button, [false; 2], true, false, &mut |w| log.push(w.to_owned())).tick);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            (ticks, t)
        };
        // Nothing is kept ready yet, so a tap only says so.
        turn(&mut c, &s, true, 0.2);
        let (_, at) = turn(&mut c, &s, false, 0.2);
        assert!(c.said(at).unwrap().contains("not kept"));
        assert!(!c.filming());
        // Held: it records, once, however long the button stays down.
        turn(&mut c, &s, true, 2.0);
        let (_, at) = turn(&mut c, &s, false, 0.5);
        assert!(c.filming() && c.mark(at).unwrap().starts_with("REC 0:0"));
        c.pressed("Cross".into(), "pad A".into());
        turn(&mut c, &s, true, 0.8);
        let (_, at) = turn(&mut c, &s, false, 0.5);
        assert!(!c.filming() && c.mark(at).is_none());
        let list = std::fs::read_to_string(dir.join("a.txt")).unwrap();
        assert!(list.contains("\tCross\tpad A\r\n"), "{list}");
        // Kept ready: a tap makes a clip, and it goes on being kept.
        s.set("clips", "keep", None, Some(true.into())).unwrap();
        turn(&mut c, &s, false, 0.5);
        assert!(c.filming());
        turn(&mut c, &s, true, 0.2);
        let (_, at) = turn(&mut c, &s, false, 0.5);
        assert!(dir.join("b (last 30 s).mp4").is_file() && c.filming() && c.mark(at).is_none());
        assert_eq!(c.status(at)["files"][0]["name"], "b (last 30 s).mp4");
        assert!(log.iter().any(|l| l.starts_with("Clip saved: a.mp4")), "{log:?}");
        c.end();
        c.finish(&s, &mut |w| panic!("{w}"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
