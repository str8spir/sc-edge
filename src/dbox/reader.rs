//! From the feed's events to what there is to feel.

/// One value of an event.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i32),
    Float(f32),
    Text(String),
    Vector([f32; 3]),
    Other,
}

impl Value {
    fn number(&self) -> Option<f32> {
        match self {
            Value::Int(i) => Some(*i as f32),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }
}

/// One posted event: which, and its values by their meaning.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub key: u32,
    pub fields: Vec<(u32, Value)>,
}

impl Event {
    fn get(&self, meaning: u32) -> Option<&Value> {
        self.fields.iter().find(|f| f.0 == meaning).map(|f| &f.1)
    }
    fn number(&self, meaning: u32) -> Option<f32> {
        self.get(meaning).and_then(Value::number).filter(|n| n.is_finite())
    }
    fn vector(&self, meaning: u32) -> Option<[f32; 3]> {
        match self.get(meaning) {
            Some(Value::Vector(v)) if v.iter().all(|x| x.is_finite()) => Some(*v),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beam {
    Tractor,
    Weapon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Front,
    Back,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A shot of the gun in your hands, 0.35 to 1.
    Shot(f32),
    /// A shot of your ship's guns, 0.5 to 1 by their size. A bigger gun a moment after a smaller adds the rest.
    ShipShot(f32),
    /// A missile off your rails, with its size if the game's figure looks like one.
    Missile(Option<u8>),
    Hit { side: Option<Side>, strength: f32, hull: bool },
    Explosion(f32),
    /// A beam in your hands and its strength; `None` as it stops.
    Beam(Option<(Beam, f32)>),
    /// The feed's own flag on what is in your hands, for every frame it is up and once as it drops. With the
    /// tractor beam: it has something (recorded 30 Dec 2026: down while the beam is at nothing, up from the
    /// moment an object hangs on it until it is let go, the button long released).
    Grip(bool),
    /// The game's own shake of a jump point, 0 to 1.
    Jump(f32),
    /// A foot of yours going down, and how hard, 0.15 to 1.
    Step { right: bool, strength: f32 },
    /// Your push off the ground, or the landing and how hard it was.
    Leap { landed: bool, strength: f32 },
    /// Your ground vehicle: engine revs and speed (m/s), many times a second while you are in it.
    Ground { rpm: f32, speed: f32 },
}

// Figures from recorded play, as sc-shaker settled them.
const SHOT_GAP: f64 = 0.020;
const STEP_GAP: f64 = 0.2;
const OWN_GRACE: f64 = 0.03;
const SAME_FRAME: f64 = 0.012;
const STREAM_ALIVE: f64 = 0.2;
const RECOIL_FULL: f32 = 0.06;
// A round: the reading comes up again by this much (or this share of where it was) after having come
// down. Judged from the low point, not frame to frame: the feed comes at the game's frame rate.
const RISE: f32 = 0.004;
const RISE_SHARE: f32 = 0.12;
const FALL: f32 = 0.003;
const FALL_SHARE: f32 = 0.08;
const BEAM_FRAMES: u32 = 4;
const BEAM_QUIET: f64 = 0.3;
const BEAM_WEAPON: f32 = 0.04;
const BEAM_FULL: f32 = 0.07;
const TRACTOR_FULL: f32 = 0.03;
const TURRET_QUIET: f64 = 2.0;
const HIT_GAP: f64 = 0.07;
const BOOM_GAP: f64 = 0.5;
const HIT_DAMAGE: f32 = 0.05;

pub struct Reader {
    vehicle_until: f64,
    role: i32,
    flag_at: f64,
    recoil_at: f64,
    /// A ship shot waiting for its frame's flag.
    waiting: Option<(f32, f64)>,
    /// The reading has come down since the last round: the next rise is another.
    armed: bool,
    low: f32,
    peak: f32,
    top: f32,
    held: u32,
    beam: Option<Beam>,
    last_shot: f64,
    shot_strength: f32,
    last_gun: f64,
    last_hit: f64,
    last_boom: f64,
    last_missile: f64,
    /// Running hull damage totals seen.
    hull: Vec<f32>,
    airborne: bool,
    step_at: f64,
    step_right: bool,
    /// The fastest you have been falling since leaving the ground, m/s.
    fall: f32,
}

impl Default for Reader {
    fn default() -> Self {
        let never = -1e9;
        Reader {
            vehicle_until: never,
            role: 0,
            flag_at: never,
            recoil_at: never,
            waiting: None,
            armed: true,
            low: 0.0,
            peak: 0.0,
            top: 0.0,
            held: 0,
            beam: None,
            last_shot: never,
            shot_strength: 0.0,
            last_gun: never,
            last_hit: never,
            last_boom: never,
            last_missile: never,
            hull: Vec::new(),
            airborne: false,
            step_at: never,
            step_right: true,
            fall: 0.0,
        }
    }
}

fn unit(value: f32, full: f32) -> f32 {
    (value / full).clamp(0.0, 1.0)
}

impl Reader {
    fn gun_kick(&mut self, strength: f32, t: f64, out: &mut Vec<Cue>) {
        self.last_gun = t;
        if t - self.last_shot > SHOT_GAP {
            out.push(Cue::ShipShot(strength));
            (self.last_shot, self.shot_strength) = (t, strength);
        } else if strength > self.shot_strength {
            out.push(Cue::ShipShot(strength - self.shot_strength));
            self.shot_strength = strength;
        }
    }

    /// `t` in seconds, when the event came.
    pub fn read(&mut self, e: &Event, t: f64, out: &mut Vec<Cue>) {
        // The ship's frame comes only while seated.
        if e.key == 3 {
            self.vehicle_until = t + 1.0;
        }
        let seated = t < self.vehicle_until;
        match e.key {
            4 => {
                let shake = [54, 55, 56].iter().filter_map(|&m| e.number(m)).reduce(f32::max);
                if let Some(level) = shake {
                    out.push(Cue::Jump(level.clamp(0.0, 1.0)));
                }
            }
            // One for every gun on the ship, whoever fires it: your shot flag marks yours. Kind 2 is a
            // countermeasure, which the game's telemetry already tells.
            5 if e.number(171) != Some(2.0) && seated => {
                let strength = e.number(104).map_or(0.75, |s| (0.67 + 2.63 * s).clamp(0.5, 1.0));
                if t - self.flag_at <= OWN_GRACE || t - self.recoil_at > STREAM_ALIVE {
                    self.gun_kick(strength, t, out);
                } else {
                    self.waiting = Some((strength, t));
                }
            }
            6 => {
                if t - self.last_missile > 0.03 {
                    out.push(Cue::Missile(e.number(104).filter(|s| s.fract() == 0.0 && (1.0..=12.0).contains(s)).map(|s| s as u8)));
                }
                self.last_missile = t;
            }
            7 => self.hit(e, t, out),
            8 => {
                // Two or three of these for one blast.
                if t - self.last_boom > BOOM_GAP {
                    self.last_boom = t;
                    out.push(Cue::Explosion(e.number(39).map_or(1.0, |s| s.clamp(0.3, 1.0))));
                }
            }
            10 => self.role = e.number(38).map_or(self.role, |r| r as i32),
            13 => self.recoil(e, t, seated, out),
            // Ground vehicles send this in place of the ship's frame.
            18 => {
                self.vehicle_until = t + 1.0;
                if let (Some(rpm), Some(v)) = (e.number(1), e.vector(9)) {
                    out.push(Cue::Ground { rpm, speed: v.iter().map(|x| x * x).sum::<f32>().sqrt() });
                }
            }
            12 => self.actor(e, seated, out),
            // Only the foot going down (m39 0). Which foot the game says does not alternate in play, so
            // the sides here take turns.
            16 if !seated && e.number(39).is_none_or(|phase| phase == 0.0) && t - self.step_at >= STEP_GAP => {
                let strength = e.number(40).map_or(0.4, |s| s.clamp(0.15, 1.0));
                (self.step_at, self.step_right) = (t, !self.step_right);
                out.push(Cue::Step { right: self.step_right, strength });
            }
            _ => {}
        }
    }

    /// Leaving the ground and coming back to it, on foot: not in a seat, not weightless.
    fn actor(&mut self, e: &Event, seated: bool, out: &mut Vec<Cue>) {
        let Some(off) = e.number(39).map(|v| v != 0.0) else { return };
        let up = e.vector(9).map_or(0.0, |v| v[2]);
        if seated || e.number(40).is_some_and(|zero_g| zero_g != 0.0) {
            (self.airborne, self.fall) = (false, 0.0);
            return;
        }
        if off {
            if !self.airborne && up > 1.0 {
                out.push(Cue::Leap { landed: false, strength: unit(up, 4.0) });
            }
            self.fall = self.fall.max(-up);
        } else if self.airborne && self.fall > 1.0 {
            out.push(Cue::Leap { landed: true, strength: unit(self.fall, 8.0).max(0.3) });
        }
        if !off {
            self.fall = 0.0;
        }
        self.airborne = off;
    }

    fn recoil(&mut self, e: &Event, t: f64, seated: bool, out: &mut Vec<Cue>) {
        let Some(v) = e.vector(38) else { return };
        let recoil = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        let flagged = e.number(42).is_some_and(|f| f != 0.0);
        if !seated && (flagged || self.held > 0) {
            out.push(Cue::Grip(flagged));
        }
        self.held = if flagged { self.held + 1 } else { 0 };
        self.recoil_at = t;
        if flagged {
            self.flag_at = t;
            if let Some((strength, at)) = self.waiting {
                if t - at <= SAME_FRAME {
                    self.gun_kick(strength, t, out);
                }
            }
        }
        self.waiting = None;
        if self.armed {
            self.low = self.low.min(recoil);
        } else {
            self.peak = self.peak.max(recoil);
            if recoil < self.peak - FALL.max(FALL_SHARE * self.peak) {
                (self.armed, self.low) = (true, recoil);
            }
        }
        let shot = self.held == 1 || (self.armed && recoil >= self.low + RISE.max(RISE_SHARE * self.low));
        if shot {
            (self.armed, self.peak) = (false, recoil);
        }
        self.top = if self.held <= 1 { recoil } else { self.top.max(recoil) };
        if !seated && shot && t - self.last_shot > SHOT_GAP {
            out.push(Cue::Shot(unit(recoil, RECOIL_FULL).max(0.35)));
            self.last_shot = t;
        } else if seated && self.role == 2 && self.held == 1 && t - self.last_gun > TURRET_QUIET && t - self.last_shot > SHOT_GAP {
            // A remote turret posts no shot event of its own.
            out.push(Cue::ShipShot(0.75));
            (self.last_shot, self.shot_strength) = (t, 0.75);
        }
        let weapon = self.top >= BEAM_WEAPON;
        let on = !seated && recoil > 0.0015 && self.held >= BEAM_FRAMES && t - self.last_shot > BEAM_QUIET;
        let kind = on.then_some(if weapon { Beam::Weapon } else { Beam::Tractor });
        match kind {
            Some(Beam::Weapon) => out.push(Cue::Beam(Some((Beam::Weapon, unit(recoil, BEAM_FULL))))),
            Some(Beam::Tractor) => out.push(Cue::Beam(Some((Beam::Tractor, unit(recoil, TRACTOR_FULL).max(0.3))))),
            None if self.beam.is_some() => out.push(Cue::Beam(None)),
            None => {}
        }
        self.beam = kind;
    }

    fn hit(&mut self, e: &Event, t: f64, out: &mut Vec<Cue>) {
        let size = |damage: f32| unit(damage, HIT_DAMAGE).powf(0.4).max(0.25);
        let shield = e.number(40);
        let hull = e.number(39).filter(|&h| h > 0.0);
        let strength = match (hull, shield) {
            (Some(total), _) => {
                // A running total per part: the hit is what it added to the nearest total below.
                let below = self.hull.iter().enumerate().filter(|h| *h.1 <= total).max_by(|a, b| a.1.total_cmp(b.1)).map(|h| h.0);
                let size = match below {
                    Some(i) => size(total - self.hull.swap_remove(i)),
                    None => 0.6,
                };
                self.hull.push(total);
                (1.25 * size).min(1.0)
            }
            (None, Some(damage)) => size(damage),
            (None, None) => 1.0,
        };
        if t - self.last_hit < HIT_GAP {
            return;
        }
        self.last_hit = t;
        // Where it landed, from the ship's middle: x to the right, y forward. Not yet checked in play.
        let side = e.vector(38).filter(|v| v[0] != 0.0 || v[1] != 0.0).map(|[x, y, _]| match (x.abs() > y.abs(), x > 0.0, y > 0.0) {
            (true, true, _) => Side::Right,
            (true, false, _) => Side::Left,
            (false, _, true) => Side::Front,
            (false, _, false) => Side::Back,
        });
        out.push(Cue::Hit { side, strength, hull: hull.is_some() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(y: f32, flag: i32) -> Event {
        Event { key: 13, fields: vec![(38, Value::Vector([0.0, y, 0.0])), (42, Value::Int(flag))] }
    }

    #[test]
    fn steps_and_a_jump_are_told() {
        let step = |foot: i32, phase: i32| Event { key: 16, fields: vec![(38, Value::Int(foot)), (39, Value::Int(phase)), (40, Value::Float(0.5))] };
        let actor = |off: i32, up: f32| Event { key: 12, fields: vec![(9, Value::Vector([0.0, 0.0, up])), (39, Value::Int(off)), (40, Value::Int(0))] };
        let (mut r, mut out) = (Reader::default(), Vec::new());
        for (n, e) in [step(1, 0), step(0, 1), step(1, 0), actor(0, 0.0), actor(1, 2.8), actor(1, 0.0), actor(1, -3.25), actor(0, 0.0), actor(0, 0.0)].iter().enumerate() {
            r.read(e, n as f64 / 8.0, &mut out);
        }
        assert_eq!(out, [
            Cue::Step { right: false, strength: 0.5 },
            Cue::Step { right: true, strength: 0.5 },
            Cue::Leap { landed: false, strength: 0.7 },
            Cue::Leap { landed: true, strength: 3.25 / 8.0 },
        ]);
    }

    #[test]
    fn one_kick_a_round_on_foot() {
        let (mut r, mut out) = (Reader::default(), Vec::new());
        // Three rounds, as recorded: up at once, then falling away.
        let pulse = [-0.052, -0.0634, -0.0549, -0.0328, -0.0153, -0.0085];
        let mut t = 0.0;
        for round in 0..3 {
            for (i, y) in pulse.iter().enumerate() {
                r.read(&frame(*y, i32::from(round > 0 || i == 0 || i < 6)), t, &mut out);
                t += 1.0 / 48.0;
            }
        }
        assert_eq!(out.iter().filter(|c| matches!(c, Cue::Shot(_))).count(), 3, "{out:?}");
    }

    #[test]
    fn a_trigger_held_on_an_empty_magazine_tells_nothing() {
        let (mut r, mut out) = (Reader::default(), Vec::new());
        r.read(&frame(-0.05, 1), 0.0, &mut out);
        out.clear();
        for n in 1..150 {
            r.read(&frame(0.0, 1), f64::from(n) / 48.0, &mut out);
        }
        assert!(out.iter().all(|c| *c == Cue::Grip(true)), "{out:?}");
    }

    /// Recorded 30 Dec 2026: the beam at nothing, then with an object on it, whose reading is next to nothing.
    #[test]
    fn the_flag_says_whether_the_tractor_beam_has_something() {
        let (mut r, mut out) = (Reader::default(), Vec::new());
        for n in 0..100 {
            r.read(&frame(0.00004, 0), f64::from(n) / 100.0, &mut out);
        }
        assert!(out.is_empty(), "{out:?}");
        for n in 100..300 {
            r.read(&frame([0.019, 0.0019, 0.0005, 0.0026][if n == 100 { 0 } else { 1 + n % 3 }], 1), n as f64 / 100.0, &mut out);
        }
        r.read(&frame(0.0009, 0), 3.0, &mut out);
        r.read(&frame(0.0, 0), 3.01, &mut out);
        let grips: Vec<bool> = out.iter().filter_map(|c| if let Cue::Grip(g) = c { Some(*g) } else { None }).collect();
        assert_eq!((grips.len(), grips.iter().filter(|g| **g).count(), grips.last()), (201, 200, Some(&false)));
        // In a seat the flag is the turret's.
        out.clear();
        r.read(&Event { key: 3, fields: vec![] }, 4.0, &mut out);
        r.read(&frame(0.01, 1), 4.1, &mut out);
        assert!(!out.iter().any(|c| matches!(c, Cue::Grip(_))), "{out:?}");
    }

    /// The CQ7 on automatic as recorded in play, a thousand times the reading: it never falls away.
    #[test]
    fn automatic_fire_that_never_falls_away_is_round_by_round() {
        let trace = [31, 31, 33, 38, 42, 41, 41, 40, 39, 37, 36, 34, 33, 32, 32, 32, 31, 31, 34, 39, 42, 41, 41, 40, 39, 38, 36, 35, 34, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 31, 33, 38, 42, 41, 41, 40, 39];
        let (mut r, mut out) = (Reader::default(), Vec::new());
        for (n, v) in trace.iter().enumerate() {
            r.read(&frame(-(*v as f32) / 1000.0, 1), n as f64 / 130.0, &mut out);
        }
        out.retain(|c| !matches!(c, Cue::Grip(_)));
        // The pull itself, then one for each of the two upturns after it; no beam.
        assert_eq!(out.len(), 3, "{out:?}");
        assert!(out.iter().all(|c| matches!(c, Cue::Shot(_))), "{out:?}");
    }

    #[test]
    fn a_ship_shot_is_yours_only_with_your_flag_up() {
        let (mut r, mut out) = (Reader::default(), Vec::new());
        r.read(&Event { key: 3, fields: vec![] }, 0.0, &mut out);
        let shot = Event { key: 5, fields: vec![(104, Value::Float(0.03)), (171, Value::Int(0))] };
        r.read(&frame(0.0, 0), 0.0, &mut out);
        r.read(&shot, 0.02, &mut out);
        r.read(&frame(0.0, 0), 0.04, &mut out);
        assert!(out.is_empty(), "a turret's own shot: {out:?}");
        r.read(&frame(0.0, 1), 0.06, &mut out);
        r.read(&shot, 0.065, &mut out);
        assert!(matches!(out[..], [Cue::ShipShot(s)] if (s - 0.749).abs() < 0.01), "{out:?}");
    }

    #[test]
    fn a_hit_has_a_side() {
        let (mut r, mut out) = (Reader::default(), Vec::new());
        r.read(&Event { key: 7, fields: vec![(38, Value::Vector([-9.0, 1.0, 0.0])), (40, Value::Float(0.01))] }, 0.0, &mut out);
        assert!(matches!(out[..], [Cue::Hit { side: Some(Side::Left), hull: false, .. }]), "{out:?}");
    }
}
