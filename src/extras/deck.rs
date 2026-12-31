//! Everything of the page "Ideas" in one hand: reads its switches, follows the game, plays the shows, and hands what
//! is up to the windows and the headset.

use super::{shows, stage::{Extra, How}, Extras, Far, Scene, Sight, Wishes};
use crate::draw::{live::Look, visor, Shown};
use crate::headset::Headset;
use crate::settings::Settings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

/// How things look now.
#[derive(Clone)]
pub struct Around {
    pub look: Look,
    /// The headset's scale, while there is one.
    pub headset: Option<f32>,
    pub screen: (usize, usize),
    pub hidden: bool,
    pub editing: bool,
}

/// The colour of the visor's lines, their design, and its shape.
type Lined = ([u8; 3], visor::Lines, (usize, usize));

pub struct Deck {
    extra: Extra,
    pub follow: Extras,
    pub wishes: Wishes,
    read: u64,
    told: Scene,
    dressed: Option<([u8; 3], u32, String)>,
    /// What is being shown without the game, and since when.
    show: Option<(String, f64)>,
    /// What each craft's jumps cost, kept from one day to the next.
    file: PathBuf,
    kept: usize,
    heading: (Option<i32>, f64),
    /// The visor's lines as last drawn, those asked for and since when, and the number of the newest.
    rim: Option<Lined>,
    rim_asked: (Option<Lined>, f64),
    rim_number: Arc<AtomicU64>,
    wipe: Wipe,
    shots: (bool, u32),
}

/// A swipe from side to side over the touchpad, as over a pane of glass.
#[derive(Default)]
struct Wipe {
    from: Option<(u8, u16, u16, f64)>,
    done: bool,
}

impl Wipe {
    fn step(&mut self, t: f64, touch: Option<(u8, u16, u16)>) -> bool {
        let Some((n, x, y)) = touch else {
            *self = Wipe::default();
            return false;
        };
        let from = *self.from.get_or_insert((n, x, y, t));
        if from.0 != n {
            *self = Wipe { from: Some((n, x, y, t)), done: false };
            return false;
        }
        let wiped = !self.done && x.abs_diff(from.1) > 620 && y.abs_diff(from.2) < 300 && t - from.3 < 0.9;
        self.done |= wiped;
        wiped
    }
}

/// The learned file: a craft and what a metre costs, a line each.
fn learned(text: &str) -> impl Iterator<Item = (String, f64)> + '_ {
    text.lines().filter_map(|l| l.split_once(' ')).filter_map(|(c, v)| Some((c.to_owned(), v.trim().parse().ok().filter(|v: &f64| v.is_finite() && *v > 0.0)?)))
}

impl Deck {
    pub fn start(around: &Around, headset: Headset, file: PathBuf, open: impl Fn(usize) -> Shown + Send + 'static) -> Deck {
        let mut follow = Extras::default();
        follow.cards.learned.extend(learned(&std::fs::read_to_string(&file).unwrap_or_default()));
        let kept = follow.cards.learned.len();
        let how = How { look: around.look.clone(), headset: around.headset, screen: around.screen };
        Deck { extra: Extra::start(how, headset, open), follow, wishes: Wishes::default(), read: u64::MAX, told: Scene::default(), dressed: None, show: None, file, kept, heading: (None, 0.0), rim: None, rim_asked: (None, 0.0), rim_number: Arc::default(), wipe: Wipe::default(), shots: (false, 0) }
    }

    /// Puts away what stands there until you do something.
    pub fn clear(&mut self) {
        self.follow.cards.clear();
    }

    pub fn shows(&self) -> bool {
        self.show.is_some()
    }

    /// Plays an idea, by its name on the page.
    pub fn show(&mut self, t: f64, name: &str) {
        let name = match name {
            "far" => match self.wishes.far { Far::Card => "far", Far::Edge => "far-edge", _ => "far-ring" },
            other => other,
        };
        self.show = Some((name.to_owned(), t));
    }

    /// `touch` is the finger on the pad.
    pub fn step(&mut self, t: f64, settings: &Settings, around: &Around, headset: &Headset, mut sight: Sight, touch: Option<(u8, u16, u16)>) {
        if self.read != settings.revision() {
            self.read = settings.revision();
            self.wishes = Wishes::read(settings);
        }
        // Only what is its own: tricks.rs has buttons on that page too.
        for c in settings.take("ideas", |n| n == "clear" || shows::NAMES.contains(&n)) {
            if c.name == "clear" { self.clear() } else { self.show(t, &c.name) }
        }
        sight.wiped = self.wishes.mist && self.wipe.step(t, touch.filter(|_| sight.on_foot && sight.in_view));
        // A shot is a pull past its point, if nothing better tells.
        if let Some(wall) = sight.wall.filter(|_| sight.shots == 0) {
            let past = if self.shots.0 { sight.pull > wall - 0.08 } else { sight.pull > wall };
            self.shots.1 += u32::from(past && !self.shots.0);
            self.shots.0 = past;
            sight.shots = self.shots.1;
        }
        let mut scene = self.follow.step(t, sight, &self.wishes);
        if self.follow.cards.learned.len() != self.kept {
            self.kept = self.follow.cards.learned.len();
            let all: String = self.follow.cards.learned.iter().map(|(c, v)| format!("{c} {v:e}\n")).collect();
            let _ = std::fs::write(&self.file, all);
        }
        if around.hidden {
            scene = Scene::default();
        }
        if let Some((name, since)) = &self.show {
            let at = t - since;
            match shows::scene(name, at) {
                Some(s) => {
                    if let Some((turn, lift)) = shows::turn(name, at) {
                        crate::sway::set(turn, 0.0, lift);
                    }
                    scene = s;
                    if name == "names" {
                        // Each go is a name of its own.
                        scene.title.iter_mut().for_each(|t| t.number = 1_000_000 + (*since * 10.0) as u32);
                    }
                    let own = (*since * 10.0) as u32 * 10;
                    scene.blow.iter_mut().for_each(|b| b.number = b.number.wrapping_add(own));
                }
                None => {
                    if shows::turn(name, at).is_some() {
                        crate::sway::set(0.0, 0.0, 0.0);
                    }
                    self.show = None;
                }
            }
        } else if around.editing {
            scene = shows::standing(&self.wishes);
        }
        let key = (around.look.accent, around.look.scale.to_bits(), format!("{:?} {:?} {:?} {:?}", around.look.fonts.maker.map(|m| m.colour()), around.look.finish, around.headset.map(f32::to_bits), around.screen));
        if self.dressed.as_ref() != Some(&key) {
            self.dressed = Some(key);
            self.extra.how(How { look: around.look.clone(), headset: around.headset, screen: around.screen });
        }
        // The visor's lines go by its colour and shape. While that is being changed they wait until it holds still.
        let set = headset.visor();
        let (w, h, _) = set.points();
        let rim = (around.look.accent, set.lines, (w, h));
        if self.rim_asked.0 != Some(rim) {
            self.rim_asked = (Some(rim), t);
        }
        let still = t - self.rim_asked.1 >= 0.2 || self.rim.is_none_or(|r| r.2 == rim.2);
        if self.rim != Some(rim) && still && around.headset.is_some() {
            self.rim = Some(rim);
            let (headset, look) = (headset.clone(), around.look.clone());
            let newest = self.rim_number.clone();
            let mine = newest.fetch_add(1, Relaxed) + 1;
            std::thread::spawn(move || {
                let lines = visor::rim(&look, rim.1, rim.2);
                // Others may have been asked for since.
                if newest.load(Relaxed) == mine {
                    headset.rim(lines);
                }
            });
        }
        if scene != self.told {
            self.told.clone_from(&scene);
            self.extra.show(scene);
        }
        // The compass at the visor's brow, in half degrees and ten times a second.
        let at = sight.ship.filter(|_| around.headset.is_some() && !around.hidden && settings.flag("vr.visor") && settings.flag("vr.visor_rim")).and_then(|s| s.heading).map(|h| (h * 2.0).round() as i32);
        if at != self.heading.0 && t - self.heading.1 >= 0.1 {
            self.heading = (at, t);
            headset.heading(at.map(|h| visor::heading(&around.look, h as f32 / 2.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wipe_goes_across_once_for_a_finger() {
        let mut w = Wipe::default();
        assert!(!w.step(0.0, Some((1, 200, 500))));
        assert!(!w.step(0.1, Some((1, 600, 510))));
        assert!(w.step(0.2, Some((1, 900, 520))));
        assert!(!w.step(0.3, Some((1, 1500, 520))), "once");
        w.step(0.4, None);
        assert!(!w.step(1.0, Some((2, 900, 100))) && !w.step(1.2, Some((2, 900, 900))), "up and down is the wheel");
        assert!(!w.step(2.0, Some((3, 200, 500))) && !w.step(4.0, Some((3, 1200, 500))), "too slow");
    }

    #[test]
    fn what_jumps_cost_is_read_back() {
        let all: Vec<_> = learned("DRAK_Cutlass_Black 2.5e-12\nbad\nAEGS_Gladius nan\n").collect();
        assert_eq!(all, [("DRAK_Cutlass_Black".to_owned(), 2.5e-12)]);
    }
}
