//! The trigger effects, and which one fits what.

use crate::item::Kind;
use crate::layer::Layer;

/// What the pad's trigger does by itself. Places run 0 to 9 along the pull, strengths 1 to 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Effect {
    #[default]
    Off,
    /// Resists from `from` on.
    Resist { from: u8, force: u8 },
    /// Resists from `from`, and gives way after `to`, like a gun's trigger.
    Break { from: u8, to: u8, force: u8 },
    /// Shakes from `from` on, `hz` times a second.
    Shake { from: u8, force: u8, hz: u8 },
}

impl Effect {
    /// The eleven bytes of the pad's report.
    pub fn bytes(self) -> [u8; 11] {
        let mut b = [0; 11];
        let zones = |from: u8, force: u8| {
            let f = u32::from(force.clamp(1, 8) - 1);
            (from.min(9)..10).fold((0u16, 0u32), |(on, forces), i| (on | 1 << i, forces | f << (3 * i)))
        };
        match self {
            Effect::Off => b[0] = 0x05,
            Effect::Resist { from, force } => {
                let (on, forces) = zones(from, force);
                b[0] = 0x21;
                b[1..3].copy_from_slice(&on.to_le_bytes());
                b[3..7].copy_from_slice(&forces.to_le_bytes());
            }
            Effect::Break { from, to, force } => {
                let from = from.clamp(2, 7);
                let to = to.clamp(from + 1, 8);
                b[0] = 0x25;
                b[1..3].copy_from_slice(&(1u16 << from | 1 << to).to_le_bytes());
                b[3] = force.clamp(1, 8) - 1;
            }
            Effect::Shake { from, force, hz } => {
                let (on, forces) = zones(from, force);
                b[0] = 0x26;
                b[1..3].copy_from_slice(&on.to_le_bytes());
                b[3..7].copy_from_slice(&forces.to_le_bytes());
                b[9] = hz.max(1);
            }
        }
        b
    }

    /// Weaker or stronger by `by` (1 = as made); off at 0.
    pub fn scaled(self, by: f32) -> Effect {
        if by <= 0.0 {
            return Effect::Off;
        }
        let s = |f: u8| (f32::from(f) * by).round().clamp(1.0, 8.0) as u8;
        match self {
            Effect::Off => Effect::Off,
            Effect::Resist { from, force } => Effect::Resist { from, force: s(force) },
            Effect::Break { from, to, force } => Effect::Break { from, to, force: s(force) },
            Effect::Shake { from, force, hz } => Effect::Shake { from, force: s(force), hz },
        }
    }
}

/// A push of the two motors, 0 to 1: the heavy one and the light one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Push {
    pub heavy: f32,
    pub light: f32,
    pub secs: f64,
}

pub(crate) const fn push(heavy: f32, light: f32, secs: f64) -> Push {
    Push { heavy, light, secs }
}

/// A trigger's feel: at rest, and pulled past `at` (of 255).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    pub rest: Effect,
    pub pulled: Effect,
    pub at: u8,
    /// Once, as it is pulled.
    pub kick: Option<Push>,
    /// As long as it is pulled: this push, so many times a second.
    pub beat: Option<(Push, f64)>,
    /// Seconds to charge; the kick then comes on letting go. 0 for none. The resistance climbs from
    /// `rest`'s force to `pulled`'s.
    pub charge: f32,
    /// A shake at the finger once charged.
    pub buzz: bool,
    /// So many shots, `beat`'s, and then nothing until the trigger is let go. 0 for no limit.
    pub burst: u8,
    /// Two small ticks after the shot: a lever is worked.
    pub lever: bool,
    /// Seconds the barrels take to run up before the first shot.
    pub spin: f32,
    /// The pushes come unevenly, like arcing electricity.
    pub crackle: bool,
}

pub const LOOSE: Feel = Feel { rest: Effect::Off, pulled: Effect::Off, at: 255, kick: None, beat: None, charge: 0.0, buzz: false, burst: 0, lever: false, spin: 0.0, crackle: false };

/// One shot a pull.
pub(crate) const fn single(from: u8, to: u8, force: u8, kick: Push) -> Feel {
    let e = Effect::Break { from, to, force };
    Feel { rest: e, pulled: e, at: to * 25, kick: Some(kick), ..LOOSE }
}

/// Shoots on, `rate` times a second. The real rate and fire mode are not known; these are typical.
/// A click and nothing after it.
const fn click(from: u8, to: u8, force: u8, at: u8, tick: Push) -> Feel {
    Feel { rest: Effect::Break { from, to, force }, pulled: Effect::Off, at, kick: Some(tick), ..LOOSE }
}

pub(crate) const fn auto(from: u8, to: u8, force: u8, rate: u8, shake: u8, shot: Push) -> Feel {
    Feel {
        rest: Effect::Break { from, to, force },
        pulled: Effect::Shake { from: 2, force: shake, hz: rate },
        at: to * 25,
        kick: None,
        beat: Some((shot, rate as f64)),
        ..LOOSE
    }
}

/// A beam: steady, not a shot.
pub(crate) const fn beam(from: u8, force: u8, shake: u8, hz: u8, hum: Push) -> Feel {
    Feel {
        rest: Effect::Resist { from, force },
        pulled: Effect::Shake { from: 1, force: shake, hz },
        at: 60,
        kick: None,
        // Each push lasts until after the next: no gaps.
        beat: Some((hum, 5.0)),
        ..LOOSE
    }
}

/// R2 for the item in hand.
pub fn hand(kind: Kind) -> Feel {
    match kind {
        Kind::Pistol => single(2, 4, 3, push(0.15, 0.55, 0.05)),
        Kind::Smg => auto(2, 3, 3, 14, 4, push(0.10, 0.35, 0.03)),
        Kind::Rifle => auto(2, 5, 5, 11, 5, push(0.30, 0.35, 0.04)),
        Kind::Lmg => auto(2, 6, 6, 10, 7, push(0.50, 0.35, 0.05)),
        Kind::Shotgun => single(3, 5, 7, push(0.90, 0.50, 0.12)),
        Kind::Sniper => single(3, 7, 8, push(1.00, 0.70, 0.16)),
        Kind::Launcher | Kind::Railgun => single(2, 6, 7, push(1.00, 0.30, 0.30)),
        Kind::Gun => single(2, 5, 5, push(0.40, 0.40, 0.08)),
        Kind::Medical => Feel {
            rest: Effect::Resist { from: 1, force: 1 },
            pulled: Effect::Resist { from: 1, force: 2 },
            at: 60,
            kick: None,
            beat: Some((push(0.0, 0.22, 0.18), 1.6)),
            ..LOOSE
        },
        Kind::Salvage => beam(2, 2, 2, 90, push(0.0, 0.14, 0.25)),
        Kind::Mining => beam(1, 3, 3, 30, push(0.14, 0.10, 0.25)),
        Kind::Cutter => beam(2, 3, 3, 70, push(0.05, 0.18, 0.25)),
        Kind::Extinguisher => beam(2, 2, 3, 55, push(0.10, 0.12, 0.25)),
        // Free all the way, then a small click at the very end: the pin.
        Kind::Grenade => click(7, 8, 4, 190, push(0.0, 0.50, 0.03)),
        // No gun's pull: a light, even give like a plunger. The rest is the injection's own course (`pen`).
        Kind::Injector => Feel {
            rest: Effect::Resist { from: 2, force: 2 },
            pulled: Effect::Resist { from: 2, force: 2 },
            ..LOOSE
        },
        // The tractor beam's triggers go by what it holds (`Engine::loaded`).
        Kind::Empty | Kind::Tool | Kind::Tractor | Kind::Melee | Kind::Other => LOOSE,
    }
}

/// A med pen's injection, step by step: seconds from the start, then the two motors.
///
/// All the game's injector pens share one animation file, but no source gives its timing. These times are
/// guesses, to be set right from a recording of the game.
pub const PEN: [(f64, Push); 6] = [
    // Pressed against the body.
    (0.45, push(0.22, 0.0, 0.07)),
    // It fires.
    (0.65, push(0.0, 0.55, 0.025)),
    // The dose goes in, fading.
    (0.80, push(0.0, 0.12, 0.35)),
    (1.15, push(0.0, 0.08, 0.30)),
    (1.45, push(0.0, 0.04, 0.25)),
    // Pulled away.
    (1.90, push(0.0, 0.20, 0.03)),
];
/// How many of the steps are felt when it goes into someone else: the press and the shot.
pub const PEN_ON_ANOTHER: usize = 2;
/// Seconds before another injection can begin.
pub const PEN_LASTS: f64 = 2.0;

/// L2 where it aims and zooms: a soft hum for as long as it is held, light enough to hold for long.
/// No resistance that breaks and no kick: nothing is fired by it.
pub const AIM: Effect = Effect::Shake { from: 2, force: 1, hz: 40 };

/// L2 for the item in hand.
pub fn aim(kind: Kind) -> Effect {
    if kind.is_gun() { AIM } else { Effect::Off }
}

/// R2 in a vehicle.
pub fn vehicle(layer: Layer, guns: bool) -> Feel {
    match layer {
        Layer::Combat | Layer::Turret if guns => auto(2, 3, 3, 12, 4, push(0.18, 0.25, 0.04)),
        Layer::Missile => single(3, 7, 6, push(0.90, 0.30, 0.35)),
        Layer::Mining => beam(1, 3, 3, 30, push(0.18, 0.08, 0.25)),
        Layer::Salvage => beam(1, 2, 2, 80, push(0.05, 0.14, 0.25)),
        Layer::Scanning => single(2, 4, 2, push(0.0, 0.30, 0.10)),
        Layer::Quantum => Feel { rest: Effect::Resist { from: 1, force: 5 }, pulled: Effect::Resist { from: 1, force: 5 }, ..LOOSE },
        Layer::Flying | Layer::Driving => Feel { rest: Effect::Resist { from: 3, force: 1 }, pulled: Effect::Resist { from: 3, force: 1 }, ..LOOSE },
        _ => LOOSE,
    }
}
