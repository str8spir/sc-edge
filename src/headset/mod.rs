//! The HUD in the headset: what goes there, and the two ways there.
//! SteamVR (steam.rs): an overlay laid over whatever runs in SteamVR.
//! OpenKneeboard (knee.rs): a page on this PC that OpenKneeboard shows as a web dashboard, which also
//! reaches games on other OpenXR runtimes, Pimax's own among them.
//! Neither puts anything of ours into the game.

pub mod from_settings;
pub mod knee;
pub mod stage;
#[cfg(windows)]
pub mod steam;
#[cfg(windows)]
pub mod texture;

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
}

impl Default for Options {
    fn default() -> Self {
        Options { steamvr: true, kneeboard: true, port: 51777, distance: 1.0, below: 0.42, width: 0.95 }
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
        if self.port < 1024 {
            self.port = d.port;
        }
        self
    }
}

#[derive(Default)]
pub struct Shared {
    pub options: Options,
    pub stage: Stage,
    /// For the settings page.
    pub steamvr_state: String,
    pub kneeboard_state: String,
}

/// Cheap to clone; every part works on the same one.
#[derive(Clone, Default)]
pub struct Headset(Arc<Mutex<Shared>>);

impl Headset {
    pub fn new(options: Options) -> Self {
        let h = Headset::default();
        h.lock().options = options.sane();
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
        self.lock().options = options.sane();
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

    /// The craft, the height and the call to pull up, side by side.
    pub fn live(&self, picture: Option<Picture>) {
        self.lock().stage.live(picture);
    }

    /// A sample for a while, to set the place without the game.
    pub fn test(&self, picture: Picture, secs: u64) {
        self.lock().stage.test(picture, Instant::now() + Duration::from_secs(secs));
    }
}
