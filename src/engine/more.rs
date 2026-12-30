//! What a vehicle and the tractor beam add on top: pedal, brakes, quantum drive, missiles.

use super::Engine;
use crate::buttons;
use crate::dbox::Cue;
use crate::feel::{push, Effect};
use crate::layer::Layer;
use crate::snapshot::{Mode, Place, Quantum, Role, Ship, Snapshot};

/// A tool's beam is off this long after the game last said it is on. It says so with every frame it draws.
pub(super) const GONE: f64 = 0.2;
/// How long both triggers click as the tractor beam takes hold, and one long pulse while it holds.
const CLICK: f64 = 0.07;
const PULSE: f64 = 1.6;

/// What the triggers do while the tractor beam holds something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hold {
    /// A long, soft purr with every pulse of the hum.
    #[default]
    Purr,
    /// They tighten and ease with it, without shaking.
    Swell,
    /// Only the click as it takes hold.
    Click,
}

#[derive(Default)]
pub struct More {
    pub jump_since: f64,
    jumping: bool,
    eta: Option<f32>,
    speed: f32,
    speed_at: f64,
    slowing_until: f64,
    kicked: bool,
    went: bool,
    /// Since when the tractor beam has had something.
    load: Option<f64>,
}

/// A ground vehicle's weight, 0 light, 1 medium, 2 heavy, by its class name.
pub fn weight_class(class: &str) -> usize {
    let class = class.to_ascii_lowercase();
    let is = |names: &[&str]| class.split('_').any(|p| names.contains(&p));
    if is(&["ptv", "utv", "stv", "mule", "buggy"]) {
        0
    } else if is(&["storm", "nova", "ballista", "centurion", "hm6", "spartan"]) {
        2
    } else {
        1
    }
}

/// How deep R2 goes for the jump: past the wall, which gives way near the very end.
pub(super) const WALL: u8 = 232;

/// The drive waits for R2.
pub(super) fn jumps(ship: &Ship, layer: Layer) -> bool {
    !ship.ground && layer != Layer::Menu && ship.quantum_ready()
}

/// What the game says of your seat's guns: a menu open, an armistice, the mode, whether there is a ship, and
/// its guns powered and none ready.
type Said = (bool, bool, i32, Option<(bool, bool)>);

/// The game's word on your guns, since when, and whether a shot has shown it to be wrong.
#[derive(Default)]
pub(super) struct Word {
    said: Option<(Said, f64)>,
    pub(super) wrong: bool,
}

/// A word this old is no longer on its way: the last round and the news that it was the last may cross.
const SETTLED: f64 = 0.5;

impl Hold {
    pub fn named(name: &str) -> Hold {
        match name {
            "swell" => Hold::Swell,
            "click" => Hold::Click,
            _ => Hold::Purr,
        }
    }
}

impl Engine {
    /// The game's state with what your own shots have disproved put right, or `None` where it stands.
    /// After its window was away the game can go on saying that your guns cannot fire while they do, until
    /// the seat is taken anew; R2 would stay loose all that time.
    pub(super) fn believed(&mut self, t: f64, s: &Snapshot, r2: u8) -> Option<Snapshot> {
        let ship = s.ship.as_ref();
        let turret = s.role == Role::Gunner as i32 || s.mode == Mode::Turret as i32 || crate::context::turret_seat(&s.seat);
        // Pedals stay pedals, and under quantum or in NAV no gun is yours to fire.
        let pedals = !turret && (crate::context::ground_seat(&s.seat) || ship.is_some_and(|v| v.ground && !v.hover));
        // A mere seat has no guns, whoever fires.
        let yours = turret || ship.is_some() || s.seat.contains("Pilot");
        if !s.in_game || s.place != Place::Seat || pedals || !yours || ship.is_some_and(|v| v.quantum == Quantum::Traveling as i32 || v.nav() == Some(true)) {
            self.word = Word::default();
            return None;
        }
        let said = (s.menu, s.armistice, s.mode, ship.map(|v| (v.guns, v.dry)));
        if self.word.said.is_none_or(|w| w.0 != said) {
            self.word = Word { said: Some((said, t)), wrong: false };
        }
        let flying = [Mode::Unspecified, Mode::Inactive, Mode::Flight].iter().any(|m| *m as i32 == s.mode) || ship.is_none();
        if !(s.menu || s.armistice || ship.is_some_and(|v| v.dry || !v.guns) || flying && !turret) {
            return None;
        }
        // Only with your own finger on it: a gunner of yours fires too.
        let old = self.word.said.is_some_and(|w| t - w.1 > SETTLED);
        self.word.wrong |= old && r2 > 30 && self.cues.iter().any(|c| matches!(c, Cue::ShipShot(_)));
        self.word.wrong.then(|| {
            let mut s = s.clone();
            (s.menu, s.armistice) = (false, false);
            if flying && !turret {
                s.mode = Mode::Combat as i32;
            }
            let v = s.ship.get_or_insert_with(Default::default);
            (v.guns, v.dry) = (true, false);
            s
        })
    }

    /// Whether the game's word on your guns is not believed now.
    pub fn disbelieves(&self) -> bool {
        self.word.wrong
    }

    /// Scales the pushes added since `from` by a group's strength.
    pub(super) fn share(&mut self, from: usize, by: f32) {
        for (_, p) in self.pushes.iter_mut().skip(from) {
            *p = push((p.heavy * by).min(1.0), (p.light * by).min(1.0), p.secs);
        }
    }

    /// A missile leaving, by its size.
    pub(super) fn launch(&mut self, t: f64, size: Option<u8>) {
        let stages: &[(f64, f32, f32, f64)] = match size {
            // Small: a snap and a whoosh.
            Some(1..=2) => &[(0.0, 0.30, 0.90, 0.05), (0.05, 0.0, 0.45, 0.25)],
            // Middle: a clunk off the rail, then the push.
            Some(3..=5) | None => &[(0.0, 0.90, 0.40, 0.08), (0.14, 0.45, 0.60, 0.30)],
            Some(6..=8) => &[(0.0, 1.0, 0.30, 0.14), (0.20, 0.75, 0.50, 0.45)],
            // Torpedo: a long, deep release.
            _ => &[(0.0, 1.0, 0.10, 0.25), (0.25, 0.85, 0.20, 0.60), (0.85, 0.45, 0.10, 0.50)],
        };
        self.pushes.extend(stages.iter().map(|&(after, h, l, secs)| (t + after, push(h, l, secs))));
    }

    /// The grind of braking in space, for as long as speed is being shed. 0 to 1.
    pub(super) fn braking(&mut self, t: f64, ship: &Ship, layer: Layer) -> f32 {
        if t - self.more.speed_at >= 0.1 {
            if ship.speed < self.more.speed - 0.3 {
                self.more.slowing_until = t + 0.25;
            }
            (self.more.speed, self.more.speed_at) = (ship.speed, t);
        }
        if ship.ground || layer.on_foot() || !self.brake || t > self.more.slowing_until {
            return 0.0;
        }
        0.08 + 0.27 * (ship.speed / 200.0).min(1.0)
    }

    /// The tractor beam. Both triggers are limp until it has something; then they click once, and go with the slow
    /// pulse of the hum while it holds. The one you pull ticks as well, quicker the deeper it is: the load moves.
    /// Gives the hum of the two motors.
    pub(super) fn loaded(&mut self, t: f64, in_hand: bool, pull: [u8; 2], l2: &mut Effect, r2: &mut Effect) -> [f32; 2] {
        if !in_hand {
            self.more.load = None;
            return [0.0; 2];
        }
        (*l2, *r2) = (Effect::Off, Effect::Off);
        // The game tells it over the D-BOX feed. Without that, a beam that is on, or a load being moved, is taken for one.
        let deep = pull[0].max(pull[1]);
        let has = if self.live { self.feed.beam.is_some() } else { deep > 30 || self.buttons & (buttons::bit("l1") | buttons::bit("r1")) != 0 };
        let by = self.strengths.tractor;
        let bump = |h: f32, l: f32, secs| push((h * by).min(1.0), (l * by).min(1.0), secs);
        match (has, self.more.load) {
            (true, None) => {
                self.more.load = Some(t);
                self.pushes.push((t, bump(0.50, 0.45, 0.06)));
            }
            (false, Some(_)) => {
                // Gone again: a light tap, and the triggers are free.
                self.more.load = None;
                self.pushes.push((t, bump(0.0, 0.30, 0.04)));
            }
            _ => {}
        }
        let Some(since) = self.more.load else { return [0.0; 2] };
        if t - since < CLICK {
            // One stroke of the trigger's own motor.
            let click = Effect::Shake { from: 0, force: 5, hz: 15 }.scaled(by);
            (*l2, *r2) = (click, click);
            return [0.0; 2];
        }
        // From nothing up and down again, once every pulse.
        let turn = (t - since - CLICK) / PULSE;
        let swell = (0.5 - 0.5 * (turn * std::f64::consts::TAU).cos()) as f32;
        let effect = |p: u8| match (p, self.hold) {
            (_, Hold::Click) => Effect::Off,
            (131.., _) => Effect::Shake { from: 0, force: 2, hz: 8 },
            (31.., _) => Effect::Shake { from: 0, force: 2, hz: 4 },
            _ if swell < 0.3 => Effect::Off,
            (_, Hold::Purr) => Effect::Shake { from: 0, force: 1 + u8::from(swell > 0.75), hz: 25 },
            (_, Hold::Swell) => Effect::Resist { from: 0, force: 1 + (swell * 2.0).round() as u8 },
        };
        (*l2, *r2) = (effect(pull[0]).scaled(by), effect(pull[1]).scaled(by));
        let moving = f32::from(deep) / 255.0;
        [(0.07 + 0.13 * swell + 0.08 * moving) * by, 0.03 * swell * by]
    }

    pub(super) fn more_triggers(&mut self, t: f64, ship: Option<&Ship>, layer: Layer, pull: [u8; 2], r2: &mut Effect) {
        let Some(ship) = ship.filter(|_| !layer.on_foot()) else {
            (self.more.jumping, self.more.eta) = (false, None);
            return;
        };

        // A ground vehicle's pedal: easy to the wall at half way, then the kickdown's click.
        if layer == Layer::Driving && ship.ground {
            let force = [4, 6, 8][weight_class(&ship.class)];
            *r2 = Effect::Break { from: 5, to: 7, force };
            let down = if self.more.kicked { pull[1] > 175 } else { pull[1] >= 200 };
            if down && !self.more.kicked {
                let heavy = [0.35, 0.55, 0.85][weight_class(&ship.class)];
                self.pushes.push((t, push(heavy, 0.7, 0.05)));
            }
            self.more.kicked = down;
        } else {
            self.more.kicked = false;
        }

        // The quantum drive: R2 tightens as it spools, gives way at the press that goes.
        if ship.nav() == Some(true) && !ship.ground && layer != Layer::Menu {
            if ship.quantum_ready() {
                *r2 = if self.walled() { Effect::Break { from: 6, to: 8, force: 8 } } else { Effect::Break { from: 2, to: 4, force: 7 } };
                let down = pull[1] > if self.walled() { WALL } else { 100 };
                if down && !self.more.went {
                    self.pushes.push((t, push(0.0, 0.9, 0.04)));
                }
                self.more.went = down;
            } else if ship.spool > 0.02 && ship.spool < 0.995 && ship.quantum != Quantum::Traveling as i32 {
                *r2 = Effect::Resist { from: 1, force: 1 + (ship.spool * 6.0) as u8 };
            }
        }
        let jumping = ship.quantum == Quantum::Traveling as i32;
        if jumping && !self.more.jumping {
            self.more.jump_since = t;
        }
        if self.more.jumping && !jumping {
            // Arrived: one soft thud after the drive's own.
            self.pushes.push((t + 0.55, push(0.45, 0.10, 0.20)));
        }
        self.more.jumping = jumping;
        // Ten seconds out.
        if jumping && self.more.eta.is_some_and(|e| e > 10.0) && ship.eta.is_some_and(|e| e <= 10.0) {
            self.pushes.extend([0.0, 0.16].map(|after| (t + after, push(0.3, 0.7, 0.07))));
        }
        self.more.eta = ship.eta;
    }
}
