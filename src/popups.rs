//! Keeps the tiles above the HUD moving on a thread of its own, so that the buttons never wait for a picture.
//! With nothing up, or nothing that moves, it sleeps.

use crate::draw::motion::{Stage, Style, Tile};
use crate::draw::Shown;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Mail {
    tiles: Option<(Vec<Tile>, Style, f32)>,
    pull: Option<f32>,
}

#[derive(Clone)]
pub struct Popups {
    mail: Arc<(Mutex<Mail>, Condvar)>,
    /// Whether R2 fills a tile now.
    pulls: Arc<AtomicBool>,
}

impl Popups {
    pub fn start(shown: Shown) -> Popups {
        let me = Popups { mail: Arc::default(), pulls: Arc::default() };
        let it = me.clone();
        std::thread::spawn(move || it.run(&shown));
        me
    }

    /// The tiles that are to be up now, how they move, and how many pixels a unit is.
    pub fn set(&self, tiles: Vec<Tile>, style: Style, scale: f32) {
        self.post(|m| m.tiles = Some((tiles, style, scale)));
    }

    /// How far R2 is down, 0 to 1.
    pub fn pull(&self, pull: f32) {
        if self.pulls.load(SeqCst) {
            self.post(|m| m.pull = Some(pull));
        }
    }

    fn post(&self, write: impl FnOnce(&mut Mail)) {
        write(&mut self.mail.0.lock().unwrap_or_else(|e| e.into_inner()));
        self.mail.1.notify_one();
    }

    fn run(&self, shown: &Shown) {
        let start = Instant::now();
        let mut stage = Stage::default();
        let (mut was_up, mut due) = (false, None::<f64>);
        loop {
            let mail = {
                let full = |m: &mut Mail| m.tiles.is_none() && m.pull.is_none();
                let held = self.mail.0.lock().unwrap_or_else(|e| e.into_inner());
                let mut held = match due {
                    Some(secs) => self.mail.1.wait_timeout_while(held, Duration::from_secs_f64(secs), full).map_or_else(|e| e.into_inner().0, |g| g.0),
                    None => self.mail.1.wait_while(held, full).unwrap_or_else(|e| e.into_inner()),
                };
                std::mem::take(&mut *held)
            };
            let t = start.elapsed().as_secs_f64();
            if let Some(pull) = mail.pull {
                stage.pull(t, pull);
            }
            if let Some((tiles, style, scale)) = mail.tiles {
                if (style, scale) != (stage.style, stage.scale) {
                    stage = Stage::new(style, scale);
                }
                stage.set(t, tiles);
            }
            let began = Instant::now();
            let frame = stage.frame(t);
            self.pulls.store(stage.wants_pull(), SeqCst);
            due = stage.due(t).map(|s| (s - began.elapsed().as_secs_f64()).max(0.005));
            if frame.is_some() || was_up {
                was_up = frame.is_some();
                let mut s = shown.lock().unwrap_or_else(|e| e.into_inner());
                *s = (s.0 + 1, frame);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::{motion, Fonts};
    use crate::hud::Chip;

    #[test]
    fn a_tile_opens_calls_and_goes_and_then_the_thread_rests() {
        let shown: Shown = Arc::default();
        let popups = Popups::start(shown.clone());
        let m = crate::map::Mapper::new(crate::map::read(crate::map::OWN).unwrap());
        let mut panel = crate::hud::Hud::default().step(0.0, 0, &m, true, false);
        let r2 = crate::buttons::bit("r2");
        panel.pops = vec![Chip { buttons: r2, either: false, how: "hold".into(), label: "Quantum travel".into(), mark: None }];
        panel.glow = Some((r2, [80, 240, 140]));
        let fonts = Fonts::load().unwrap();
        let now = || shown.lock().unwrap().0;
        popups.set(motion::tiles(&fonts, &panel, 1.0), Style::Unfold, 1.0);
        std::thread::sleep(Duration::from_millis(700));
        let up = now();
        assert!(up > 5 && shown.lock().unwrap().1.is_some(), "{up}");
        std::thread::sleep(Duration::from_millis(400));
        assert!(now() > up + 4, "it goes on calling");
        popups.set(Vec::new(), Style::Unfold, 1.0);
        std::thread::sleep(Duration::from_millis(700));
        assert!(shown.lock().unwrap().1.is_none(), "gone");
        let rest = now();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(now(), rest, "nothing up, nothing drawn");
    }
}
