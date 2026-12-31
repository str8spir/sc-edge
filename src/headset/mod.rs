//! The HUD in the headset: what goes there, and the two ways there.
//! SteamVR (steam.rs): an overlay laid over whatever runs in SteamVR.
//! OpenKneeboard (knee.rs): a page on this PC that OpenKneeboard shows as a web dashboard, which also
//! reaches games on other OpenXR runtimes, Pimax's own among them.
//! Neither puts anything of ours into the game.

pub mod edit;
pub mod from_settings;
pub mod gaze;
pub mod knee;
#[cfg(windows)]
pub mod mirror;
pub mod sample;
pub mod stage;
#[cfg(windows)]
pub mod steam;
#[cfg(windows)]
pub mod texture;
pub mod visor;

use crate::draw::Picture;
use stage::Stage;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub steamvr: bool,
    pub kneeboard: bool,
    /// The port of the OpenKneeboard page, on this PC only.
    pub port: u16,
    /// Metres from your head to the HUD, below your eyes, and across.
    pub distance: f32,
    pub below: f32,
    pub width: f32,
    /// The HUD that belongs to the helmet.
    pub visor: visor::Set,
    /// What your eyes do to it.
    pub gaze: gaze::Wish,
}

impl Default for Options {
    fn default() -> Self {
        Options { steamvr: true, kneeboard: true, port: 51777, distance: 1.0, below: 0.42, width: 0.95, visor: visor::Set::default(), gaze: gaze::Wish::default() }
    }
}

impl Options {
    /// Values from a file edited by hand may be anything: kept where the HUD can still be seen.
    pub fn sane(mut self) -> Self {
        let d = Options::default();
        let keep = |v: f32, low: f32, high: f32, or: f32| if v.is_finite() { v.clamp(low, high) } else { or };
        self.distance = keep(self.distance, 0.4, 4.0, d.distance);
        self.below = keep(self.below, -1.0, 1.5, d.below);
        self.width = keep(self.width, 0.2, 3.0, d.width);
        self.visor = self.visor.sane();
        self.gaze = self.gaze.sane();
        if self.port < 1024 {
            self.port = d.port;
        }
        self
    }
}

/// What the page says while SteamVR has the HUD.
pub fn steam_shows() -> &'static str {
    "showing in SteamVR"
}

#[derive(Default)]
pub struct Shared {
    pub options: Options,
    pub stage: Stage,
    /// For the settings page.
    pub steamvr_state: String,
    pub kneeboard_state: String,
    /// When OpenKneeboard last asked for a picture.
    pub kneeboard_at: Option<Instant>,
}

/// Cheap to clone; every part works on the same one.
#[derive(Clone, Default)]
pub struct Headset(Arc<Mutex<Shared>>);

impl Headset {
    pub fn new(options: Options) -> Self {
        let h = Headset::default();
        h.options(options);
        h
    }

    pub fn lock(&self) -> MutexGuard<'_, Shared> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Starts both ways; each waits while its option is off.
    pub fn start(&self, say: impl Fn(&str) + Send + Sync + 'static) {
        let say = Arc::new(say);
        let (h, s) = (self.clone(), say.clone());
        std::thread::spawn(move || knee::run(h, &*s));
        #[cfg(windows)]
        {
            let h = self.clone();
            std::thread::spawn(move || steam::run(h, &*say));
        }
    }

    pub fn options(&self, options: Options) {
        let mut s = self.lock();
        s.options = options.sane();
        let set = s.options.visor;
        s.stage.setup(set);
        s.stage.wish = s.options.gaze;
    }

    /// Whether something shows it right now.
    pub fn seen(&self) -> bool {
        let s = self.lock();
        s.options.steamvr && s.steamvr_state == steam_shows() || s.options.kneeboard && s.kneeboard_at.is_some_and(|t| t.elapsed() < Duration::from_secs(20))
    }

    /// Whether SteamVR has the HUD now: only there is a gaze to be had.
    pub fn in_steamvr(&self) -> bool {
        let s = self.lock();
        s.options.steamvr && s.steamvr_state == steam_shows()
    }

    /// Whether there is a finished picture of the headset to film.
    pub fn filmable(&self) -> bool {
        #[cfg(windows)]
        return mirror::there();
        #[cfg(not(windows))]
        false
    }

    /// How much larger than they show the visor's parts are drawn, so that one is sharp when it grows.
    pub fn sharper(&self) -> f32 {
        self.lock().stage.sharper()
    }

    /// A visor with examples that reacts to your eyes.
    pub fn try_eyes(&self, secs: u64) {
        let now = Instant::now();
        self.lock().stage.try_eyes(now, now + Duration::from_secs(secs));
    }

    /// Starts the eye check, with the words that say what to do.
    pub fn check(&self, words: Picture, accent: [u8; 3]) {
        self.lock().stage.check(Instant::now(), words, accent);
    }

    /// What it found, once.
    pub fn found(&self) -> Option<gaze::Found> {
        self.lock().stage.found()
    }

    /// The words with what it found.
    pub fn told(&self, words: Picture) {
        self.lock().stage.told(Instant::now(), words);
    }

    /// While you set the visor up: how it is now, and what is being moved.
    pub fn edit(&self, new: Option<(visor::Set, visor::Moving)>) {
        self.lock().stage.edit(new);
    }

    pub fn fill(&self, boxes: stage::Boxes) {
        self.lock().stage.fill(boxes);
    }

    /// The size the visor's parts are drawn for.
    pub fn drawn(&self, size: f32) {
        self.lock().stage.drawn(size);
    }

    pub fn drawn_size(&self) -> f32 {
        self.lock().stage.drawn_size()
    }

    /// The visor's settings as they show now, half set up or not.
    pub fn visor(&self) -> visor::Set {
        self.lock().stage.now()
    }

    /// Whether anything would show the HUD: with both ways off nothing needs drawing for it.
    pub fn wanted(&self) -> bool {
        let o = self.lock().options;
        o.steamvr || o.kneeboard
    }

    /// The strip, or `None` while it is hidden. `full` is the width of a whole strip at this scale.
    pub fn strip(&self, picture: Option<Picture>, full: f32) {
        self.lock().stage.strip(picture, full);
    }

    pub fn alert(&self, picture: Option<Picture>) {
        self.lock().stage.alert(picture);
    }

    /// What was just said to you or by you, for so many seconds.
    pub fn talk(&self, picture: Option<Picture>, secs: u64) {
        self.lock().stage.talk(picture.map(|p| (p, Instant::now() + Duration::from_secs(secs))));
    }

    pub fn keys(&self, picture: Option<Picture>) {
        self.lock().stage.keys(picture);
    }

    /// The craft, the height and the call to pull up.
    pub fn live(&self, all: [Option<Picture>; 3]) {
        self.lock().stage.live(all);
    }

    /// The HUD's parts, for the visor.
    pub fn parts(&self, parts: [Option<Picture>; 4]) {
        self.lock().stage.parts(parts);
    }

    /// Whether the helmet is on, and not the HUD hidden. True while the visor is the way the HUD is shown now.
    pub fn helmet(&self, on: bool) -> bool {
        let mut s = self.lock();
        s.stage.helmet(on);
        let v = s.options.visor;
        v.on && (on || !v.plain) && (s.options.steamvr || s.options.kneeboard)
    }

    /// The visor's lines, in the colours of now.
    pub fn rim(&self, rim: crate::draw::visor::Rim) {
        self.lock().stage.rim(rim);
    }

    pub fn heading(&self, picture: Option<Picture>) {
        self.lock().stage.heading(picture);
    }

    /// A visor to look at without the game.
    pub fn sample(&self, boxes: stage::Boxes, secs: u64) {
        self.lock().stage.sample(boxes, Instant::now() + Duration::from_secs(secs));
    }

    /// One of the cards and instruments, by its number in extras/stage.rs.
    pub fn extra(&self, n: usize, picture: Option<Picture>) {
        self.lock().stage.extra(n, picture);
    }

    /// A sample for a while, to set the place without the game.
    pub fn test(&self, picture: Picture, secs: u64) {
        self.lock().stage.test(picture, Instant::now() + Duration::from_secs(secs));
    }
}
