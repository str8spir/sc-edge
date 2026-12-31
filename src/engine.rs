//! From the game's state and the triggers' pull to what the pad does.

use crate::buttons::{self, Buttons};
use crate::dbox::{Beam, Cue, Side};
use crate::feel::{self, push, Effect, Feel, Push};
use crate::gamelog::Held;
use crate::gun;
use crate::hum;
use crate::item::Kind;
use crate::landing::{Approach, Landing};
use crate::layer::{self, Layer, Steady};
use crate::learn::Learn;
use crate::tune::{self, Rhythm, Tune};
use crate::ship::{self, Profile};
use crate::snapshot::{Gear, Mode, Place, Quantum, Ship, Snapshot};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Output {
    pub l2: Effect,
    pub r2: Effect,
    /// The heavy left motor and the light right one.
    pub motors: [u8; 2],
    /// `None` leaves the light as it is.
    pub light: Option<[u8; 3]>,
    /// How many of the five small lights under the touchpad are on, from the left; `None` leaves them.
    pub lamps: Option<u8>,
}

#[derive(Clone, Copy, Debug)]
pub struct Strengths {
    pub triggers: f32,
    pub rumble: f32,
    pub light: f32,
    /// The ship's engine hum.
    pub engine: f32,
    /// By what a push is about.
    pub weapons: f32,
    pub hits: f32,
    pub vehicle: f32,
    pub alerts: f32,
    /// Your own feet: steps, jumps and landings.
    pub steps: f32,
    /// The tractor beam: triggers and hum.
    pub tractor: f32,
    /// The ticks on the way down to the ground.
    pub landing: f32,
    /// What a steady speed leaves of the engines and the air.
    pub cruise: f32,
    /// The "pull up" warning.
    pub pullup: f32,
    /// Your own heart and breath.
    pub body: f32,
}

impl Default for Strengths {
    fn default() -> Self {
        Strengths { triggers: 1.0, rumble: 1.0, light: 1.0, engine: 1.0, weapons: 1.0, hits: 1.0, vehicle: 1.0, alerts: 1.0, steps: 1.0, tractor: 1.0, landing: 1.0, body: 1.0, cruise: 0.15, pullup: 1.0 }
    }
}

#[derive(Default)]
struct Trigger {
    pulled: bool,
    since: f64,
    next_beat: f64,
}

pub struct Engine {
    pub strengths: Strengths,
    /// The pad's buttons now, for what the game does not tell: the ping and zero-G thrust.
    pub buttons: Buttons,
    /// The ship's brake is being held, on whichever button it is.
    pub brake: bool,
    /// The buttons that ping while scanning. R2 counts by its pull.
    pub ping: Buttons,
    steady: Steady,
    trigger: Trigger,
    next_heart: f64,
    /// How far into a breath, 0 to 1, and when that was.
    breath: (f64, f64),
    landing: Landing,
    next_tick: f64,
    /// Coming down on something, for the HUD.
    pub approach: Option<Approach>,
    /// True only in the step in which a landing tick starts.
    pub landing_tick: bool,
    /// Seconds to the ground, while you should pull up.
    pub pull_up: Option<f32>,
    ground: crate::pullup::PullUp,
    next_pull: f64,
    ticked: f64,
    hum: hum::Hum,
    next_warning: f64,
    next_ready: f64,
    next_near: f64,
    missile_since: Option<f64>,
    ping_since: Option<f64>,
    held: Option<String>,
    reloads: Option<u32>,
    was: Buttons,
    /// R2 and L2 were down, for the med pen.
    pen_down: [bool; 2],
    pen_in_hand: bool,
    pen_busy_until: f64,
    /// When Cross was last pressed: the layout's quick use of a med pen.
    cross_at: Option<f64>,
    /// Pushes, each from its start.
    pushes: Vec<(f64, Push)>,
    last: Option<Snapshot>,
    seated: bool,
    /// The D-BOX feed's news, to be felt at the next step.
    pub cues: Vec<Cue>,
    /// Sounds for the pad's speaker, for whoever drives the pad to take.
    pub sounds: Vec<crate::speaker::Sound>,
    /// The feed is coming in now: every hand gun's shots are then the game's, none are made up.
    pub live: bool,
    /// The HUD is showing the ground vehicle's buttons.
    pub driving: bool,
    feed: Feed,
    /// The five small lights show your shields, or on foot your health.
    pub gauge: bool,
    gauged: bool,
    /// They climb with your speed instead, 1 being the most there is; the light bar turns at the top.
    pub shift: Option<f32>,
    /// Gusts of the air you fly through.
    pub wind: bool,
    /// The rumble the game itself asks of the virtual pad: heavy, light.
    pub game_rumble: [u8; 2],
    /// Health is under half: until it is clearly back.
    pub low: bool,
    /// Your own profiles, bump, feet and sync; untouched it changes nothing.
    pub tune: Tune,
    /// The quantum jump waits behind a wall at the end of R2.
    pub wall: bool,
    /// What the triggers do while the tractor beam holds something.
    pub hold: Hold,
    pub learn: Learn,
    shot_beat: Rhythm,
    step_beat: Rhythm,
    r2_now: u8,
    more: more::More,
    word: more::Word,
}

mod more;
pub use more::{weight_class, Hold};

/// What the D-BOX feed has shown so far. Guessed pushes stop only once the real thing has been seen.
#[derive(Default)]
struct Feed {
    /// Hand weapons, by class, whose shots or beam it told.
    hand: std::collections::HashSet<String>,
    ship: bool,
    missile: bool,
    hit: bool,
    shot_at: f64,
    /// The pull already judged, by when it began; and the gun found empty: its number and reloads then.
    judged: f64,
    empty: Option<(String, u64, u32)>,
    /// A hit from in front is felt on both triggers until then.
    front_until: f64,
    beam: Option<(Beam, f32)>,
    /// When the game last said that the tool's beam is on.
    beam_at: f64,
    jump: (f32, f64),
    /// Engine revs, speed and when last told, from a ground vehicle.
    ground: (f32, f32, f64),
}

impl Default for Engine {
    fn default() -> Self {
        Engine {
            strengths: Strengths::default(),
            buttons: 0,
            brake: false,
            driving: false,
            ping: buttons::bit("r2"),
            steady: Steady::default(),
            trigger: Default::default(),
            next_heart: 0.0,
            breath: (0.0, 0.0),
            landing: Landing::default(),
            next_tick: 0.0,
            approach: None,
            landing_tick: false,
            pull_up: None,
            ground: Default::default(),
            next_pull: 0.0,
            ticked: f64::NEG_INFINITY,
            hum: hum::Hum::default(),
            next_warning: 0.0,
            next_near: 0.0,
            next_ready: 0.0,
            missile_since: None,
            ping_since: None,
            held: None,
            reloads: None,
            was: 0,
            pen_down: [false; 2],
            pen_in_hand: false,
            pen_busy_until: 0.0,
            cross_at: None,
            pushes: Vec::new(),
            last: None,
            seated: false,
            cues: Vec::new(),
            sounds: Vec::new(),
            live: false,
            feed: Feed::default(),
            gauge: false,
            gauged: false,
            shift: None,
            wind: false,
            game_rumble: [0; 2],
            low: false,
            tune: Tune::default(),
            wall: true,
            hold: Hold::default(),
            learn: Learn::default(),
            shot_beat: Rhythm::default(),
            step_beat: Rhythm::default(),
            r2_now: 0,
            more: more::More::default(),
            word: more::Word::default(),
        }
    }
}

/// Shields in a craft that has them, its health in one that has none, your own on foot. One light stays while
/// anything is left, and all five only when nothing is missing.
fn gauge(s: &Snapshot, ship: Option<&Ship>) -> Option<u8> {
    let v = match ship {
        Some(ship) if ship::unshielded(&ship.class) || ship.shields_off => ship.health?,
        Some(ship) => ship.shields.or(ship.health)?,
        None => s.health?,
    };
    Some(if v >= 0.99 { 5 } else if v <= 0.0 { 0 } else { (v * 5.0).floor().clamp(1.0, 4.0) as u8 })
}

/// From here on you are as fast as it goes, and what the light bar says then.
pub const TOP: f32 = 0.97;
pub const FAST: [u8; 3] = [170, 60, 255];

/// How many of the five lights a speed has.
pub fn climb(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 5.0 + 0.15) as u8
}

/// How hard a gust blows now, 0 to 1: it swells and drops, and no two are alike.
pub fn gust(t: f64) -> f32 {
    let slow = 0.5 + 0.5 * (t * 1.7 + 2.0 * (t * 0.61).sin()).sin();
    let quick = 0.5 + 0.5 * (t * 6.3 + 1.5 * (t * 2.3).sin()).sin();
    (slow * slow * (0.7 + 0.3 * quick)) as f32
}

pub struct Step {
    pub out: Output,
    pub layer: Layer,
    /// Sat down or went down: whatever was in hand no longer is.
    pub hands_emptied: bool,
    /// Past this pull R2's shot kicks; the game should get it no sooner.
    pub r2_point: Option<u8>,
}

/// Everything is this much stronger than first made: set after trying it in play. 100 in the settings means this.
pub const BOOST: f32 = 1.2;

/// Uneven but repeatable, 0 to 1.
fn noise(t: f64) -> f32 {
    let n = (t * 97.0) as u64;
    (n.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f32 / (1u32 << 24) as f32
}

/// How heavy a thing is to bring out.
fn draw(kind: Kind) -> f32 {
    use Kind::*;
    match kind {
        Empty | Other => 0.0,
        Pistol | Injector | Grenade | Melee => 0.15,
        Smg => 0.22,
        Rifle | Gun => 0.32,
        Shotgun | Sniper => 0.45,
        Lmg | Launcher | Railgun => 0.65,
        Medical | Tractor | Salvage | Mining | Cutter | Extinguisher | Tool => 0.28,
    }
}

fn profile(ship: &Ship) -> Option<Profile> {
    (!ship.class.is_empty()).then(|| ship::profile(&ship.class, ship.ground))
}

fn at_rest((from, force): (u8, u8)) -> Feel {
    let e = Effect::Resist { from, force };
    Feel { rest: e, pulled: e, ..feel::LOOSE }
}

impl Engine {
    /// `t` in seconds, `pull` as L2 and R2 are. `None` for a game that is not there or stands still.
    pub fn step(&mut self, t: f64, game: Option<&Snapshot>, held: &Held, pull: [u8; 2]) -> Step {
        self.gauged |= self.gauge || self.shift.is_some();
        self.landing_tick = false;
        let Some(s) = game else {
            let (tune, learn) = (std::mem::take(&mut self.tune), std::mem::take(&mut self.learn));
            *self = Engine { strengths: self.strengths, ping: self.ping, gauge: self.gauge, gauged: self.gauged, wall: self.wall, hold: self.hold, tune, learn, ..Engine::default() };
            return Step { out: Output::default(), layer: Layer::NotInGame, hands_emptied: false, r2_point: None };
        };
        let believed = self.believed(t, s, pull[1]);
        let s = believed.as_ref().unwrap_or(s);
        let mut layer = self.steady.step(layer::of(s, held.kind), t);
        // The game says "menu" or nothing useful for stretches of driving: the HUD knows better.
        if self.driving && matches!(layer, Layer::Menu | Layer::Passenger | Layer::Flying | Layer::Landed) {
            layer = Layer::Driving;
        }
        self.low = s.health.is_some_and(|h| h < if self.low { 0.52 } else { 0.5 }) && layer.on_foot();
        let from = self.pushes.len();
        self.events(t, s, layer);
        self.share(from, self.strengths.vehicle);
        self.last = Some(s.clone());

        // On foot with nothing left of the seat, a menu says nothing about the hands.
        let seated = !(layer.on_foot() || matches!(layer, Layer::Menu | Layer::NotInGame));
        let hands_emptied = seated && !self.seated;
        if layer != Layer::Menu {
            self.seated = seated;
        }

        // Something else in the hand has a weight as it comes up.
        let changed = self.held.as_ref().is_some_and(|c| *c != held.class);
        self.held = Some(held.class.clone());
        if changed && layer.on_foot() && draw(held.kind) > 0.0 {
            let w = draw(held.kind);
            self.pushes.push((t, push(w, w * 0.5, 0.08)));
        }

        // A reload: the old magazine out, the new one seated.
        if self.reloads.is_some_and(|n| held.reloads > n) && layer.on_foot() {
            self.pushes.push((t, push(0.35, 0.10, 0.07)));
            self.pushes.push((t + 0.28, push(0.10, 0.60, 0.05)));
        }
        self.reloads = Some(held.reloads);

        self.pen(t, held.kind == Kind::Injector && layer.on_foot(), pull);

        let ship = s.ship.as_ref().filter(|_| !layer.on_foot());
        // Some ground vehicles send nothing but their seat's name (the Ursa): the pedals are theirs all the same.
        let stand_in = (layer == Layer::Driving).then(|| {
            let mut v = ship.cloned().unwrap_or_else(|| Ship { name: s.seat.clone(), class: s.seat.clone(), ..Ship::default() });
            v.ground |= !v.hover;
            if let Some((_, speed)) = self.revs(t) {
                v.speed = speed;
            }
            v
        });
        let ship = stand_in.as_ref().or(ship);
        let (r2, mut l2) = if layer.on_foot() {
            // No gun fires in an armistice zone; tools and the medical gun do work there.
            if s.armistice && held.kind.is_gun() {
                (feel::LOOSE, Effect::Off)
            } else {
                (gun::held(held), feel::aim(held.kind))
            }
        } else {
            self.seat(s, ship, layer)
        };
        // Your own profile for what is in your hands, and for the ship.
        let gun_up = if layer.on_foot() { held.kind.is_gun() } else { matches!(layer, Layer::Combat | Layer::Turret) };
        let own = match ship {
            _ if !gun_up => tune::Profile::default(),
            Some(ship) => gun::chosen(&ship.weapons).map_or_else(Default::default, |w| self.tune.weapon(&tune::gun_key(&w.name))),
            None => self.tune.weapon(&tune::weapon_key(&held.class)),
        };
        let r2 = if gun_up { self.tune.shape(r2, own) } else { r2 };
        let body = ship.map_or_else(Default::default, |s| self.tune.ship(&s.class));
        self.r2_now = pull[1];
        // A gun's shot reaches the game a little past where the trigger's effect begins, never before.
        // Only while the feed is on: once it falls silent, the shots are made up again.
        let proven = self.live && if layer.on_foot() { held.kind.is_gun() || self.feed.hand.contains(&held.class) } else { matches!(layer, Layer::Combat | Layer::Turret) && self.feed.ship || layer == Layer::Missile && self.feed.missile };
        self.hear(t, held, ship, layer, r2, own);
        self.ahead(t, pull[1]);
        let from = self.pushes.len();
        let gun = if layer.on_foot() { held.kind.is_gun() } else { matches!(layer, Layer::Combat | Layer::Turret) };
        let r2_point = (gun && r2 != feel::LOOSE && r2.charge <= 0.0 && (layer.on_foot() || !r2.crackle) && r2.at < 230).then(|| r2.at + 12);
        // With real shots from the game, none are made up: and a pull with no shots feels dead.
        let feel = if proven { Feel { kick: None, beat: None, ..r2 } } else { r2 };
        let r2_feel_charge = r2.charge;
        let fires_on = r2.beat.is_some_and(|b| b.1 >= 5.0) && r2.charge <= 0.0;
        let mut r2 = self.pull(t, feel, pull[1]);
        if proven && self.trigger.pulled {
            let since = t - self.feed.shot_at;
            if fires_on {
                if since > if held.kind.beams() { more::GONE } else { 0.2 } {
                    r2 = feel.rest;
                }
            } else if since < 0.07 {
                r2 = Effect::Shake { from: 1, force: 6, hz: 30 };
            }
        }
        self.share(from, self.strengths.weapons * own.strength);
        self.more_triggers(t, ship, layer, pull, &mut r2);
        // Before a jump the game gets R2 only from behind the wall.
        let r2_point = if self.walled() && ship.is_some_and(|v| more::jumps(v, layer)) { Some(more::WALL) } else { r2_point };
        if layer.on_foot() && held.kind.is_gun() {
            if let Some(effect) = self.dry(t, held, r2_feel_charge, fires_on) {
                r2 = effect;
            }
        }
        if t < self.feed.front_until {
            (l2, r2) = (Effect::Shake { from: 0, force: 6, hz: 25 }, Effect::Shake { from: 0, force: 6, hz: 25 });
        }
        if layer == Layer::Scanning {
            if let Some(effect) = self.sonar(t, pull[1]) {
                r2 = effect;
            }
        } else {
            self.ping_since = None;
        }
        if let Some(ship) = ship {
            // Braking hard at speed, a ground vehicle's pedal pulses like one with ABS.
            if layer == Layer::Driving && ship.ground && pull[0] > 200 && ship.speed > 12.0 {
                l2 = Effect::Shake { from: 4, force: 3, hz: 12 };
            }
            // While fuel flows, a finger on R2 feels it.
            if layer == Layer::Refuel && ship.hydrogen.is_some_and(|h| h < 0.995) {
                r2 = Effect::Shake { from: 0, force: 2, hz: 30 };
            }
            if ship.boosting && ship.boost_left.is_some_and(|b| b < 0.25) && layer != Layer::Menu {
                l2 = Effect::Shake { from: 1, force: 3, hz: 6 };
            }
        }

        // The drive winding up: R2 grows heavier; the click when it is ready is the jump's own.
        if let Some(ship) = ship.filter(|v| !layer.on_foot() && layer != Layer::Menu && s.mode == Mode::QuantumNavigation as i32 && !v.quantum_ready()) {
            if ship.spool > 0.02 && ship.spool < 0.999 && ship.quantum != Quantum::Traveling as i32 {
                r2 = Effect::Resist { from: 2, force: 1 + (ship.spool * 6.0) as u8 };
            }
        }
        // A tap on L2 with each landing tick; a finger resting there feels where the ground is.
        if t - self.ticked < 0.08 && self.strengths.landing > 0.0 && !layer.on_foot() && layer != Layer::Menu {
            l2 = Effect::Shake { from: 0, force: 5, hz: 40 };
        }
        // The stick shaker: on L2, so that a gun on R2 keeps its own feel.
        if self.pull_up.is_some() && self.strengths.pullup > 0.0 && !layer.on_foot() && layer != Layer::Menu {
            l2 = Effect::Shake { from: 0, force: 7, hz: 14 };
            if pull[1] < 30 {
                r2 = l2;
            }
        }
        // In a seat, a ship's own trigger force and grip strength, where R2 is not a gun.
        if !layer.on_foot() && !gun_up {
            (l2, r2) = (l2.scaled(body.trigger), r2.scaled(body.trigger));
        }
        let mut motors = self.steadily(t, s, ship, layer).map(|m| m * body.strength);
        let hum = self.loaded(t, held.kind == Kind::Tractor && layer.on_foot(), pull, &mut l2, &mut r2);
        motors = [motors[0].max(hum[0]), motors[1].max(hum[1])];
        // Under way in a ground vehicle: a rumble that follows the pedal, and nothing with your foot off it.
        if layer == Layer::Driving && ship.is_some_and(|s| s.ground) {
            let (gas, brake) = (f32::from(pull[1]) / 255.0, f32::from(pull[0]) / 255.0);
            let by = self.strengths.vehicle * (1.0 + 0.3 * (noise(t * 3.0) - 0.5));
            // The engine's own revs where the game tells them; otherwise your foot.
            let engine = match self.revs(t) {
                Some((rpm, speed)) if speed > 0.5 || pull[1] > 20 => Some(((rpm - 850.0) / 6850.0).clamp(0.0, 1.0)),
                Some(_) => None,
                None => (pull[0].max(pull[1]) > 20).then_some(gas),
            };
            if let Some(revs) = engine {
                motors = [motors[0].max((0.05 + 0.14 * revs + 0.05 * brake) * by), motors[1].max((0.02 + 0.10 * revs * revs) * by)];
            }
        }
        for (m, game) in motors.iter_mut().zip(self.game_rumble) {
            *m = m.max(f32::from(game) / 255.0);
        }
        self.pushes.retain(|(from, p)| t < from + p.secs);
        for (from, p) in &self.pushes {
            if t >= *from {
                motors = [motors[0].max(p.heavy), motors[1].max(p.light)];
            }
        }
        let by = self.strengths;
        Step {
            out: Output {
                l2: l2.scaled(by.triggers * BOOST),
                r2: r2.scaled(by.triggers * BOOST),
                motors: motors.map(|m| ((m * by.rumble * BOOST).clamp(0.0, 1.0) * 255.0).round() as u8),
                light: (by.light > 0.0).then(|| {
                    if self.pull_up.is_some() && self.strengths.pullup > 0.0 {
                        // Two and a half times a second: quicker flashes can harm.
                        Some(if (t * 5.0) as i64 % 2 == 0 { [255, 0, 0] } else { [0, 0, 0] })
                    } else if t - self.ticked < 0.1 {
                        Some([0, 255, 60])
                    } else if ship.is_some_and(|v| !v.missile && [v.hydrogen, v.quantum_fuel].iter().flatten().any(|h| *h < 0.15)) && t % 3.0 < 0.6 {
                        // Fuel running low: amber now and then, over the shields.
                        Some([255, 120, 0])
                    } else if self.shift.is_some_and(|v| v >= TOP) && ship.is_some_and(|v| !v.missile && !v.quantum_ready() && v.shields.is_none_or(|s| s >= 0.5)) {
                        Some(FAST)
                    } else {
                        colour(t, s, ship, layer)
                    }
                }).flatten().map(|c| c.map(|v| (f32::from(v) * by.light.min(1.0)) as u8)),
                // Switched off after they were in use, they go out; never in use, they are left alone.
                lamps: if let Some(v) = self.shift.filter(|_| ship.is_some()) { Some(climb(v)) } else if self.gauge { gauge(s, ship) } else { self.gauged.then_some(0) },
            },
            layer,
            hands_emptied,
            r2_point,
        }
    }

    /// Whether the wall before a jump can be felt: with the triggers' feel at nothing there is none to pull through.
    fn walled(&self) -> bool {
        self.wall && self.strengths.triggers > 0.0
    }

    /// A light tick in the hand: a step of the speed limiter.
    pub fn tick(&mut self, t: f64) {
        self.pushes.push((t, push(0.0, 0.35 * self.strengths.vehicle.min(1.0), 0.025)));
    }

    /// A sound for the pad's speaker; few are kept if nobody takes them.
    fn sound(&mut self, s: crate::speaker::Sound) {
        if self.sounds.len() < 8 {
            self.sounds.push(s);
        }
    }

    /// Turns the D-BOX feed's news into pushes. `gun` is R2's feel for what you hold or fly with.
    fn hear(&mut self, t: f64, held: &Held, ship: Option<&Ship>, layer: Layer, gun: Feel, own: tune::Profile) {
        for cue in std::mem::take(&mut self.cues) {
            let from = self.pushes.len();
            let by = match cue {
                Cue::Shot(_) | Cue::ShipShot(_) => self.strengths.weapons * own.strength,
                Cue::Missile(_) | Cue::Beam(_) | Cue::Grip(_) => self.strengths.weapons,
                Cue::Hit { .. } | Cue::Explosion(_) => self.strengths.hits,
                Cue::Jump(_) | Cue::Ground { .. } => self.strengths.vehicle,
                Cue::Step { .. } | Cue::Leap { .. } => self.strengths.steps,
            };
            if matches!(layer, Layer::NotInGame | Layer::Menu) {
                continue;
            }
            if self.sounds.len() < 8 && !(matches!(cue, Cue::Shot(_)) && held.kind.beams()) {
                self.sounds.extend(crate::speaker::of(&cue));
            }
            let shot = gun.kick.or(gun.beat.map(|b| b.0));
            let tool = layer.on_foot() && held.kind.beams();
            match cue {
                // A tool fires no rounds: its beam is on for as long as the feed's flag is up, however the reading
                // swings meanwhile.
                Cue::Grip(true) if tool => {
                    let kind = if held.kind == Kind::Tractor { Beam::Tractor } else { Beam::Weapon };
                    self.feed.beam = Some((kind, self.feed.beam.map_or(0.35, |b| b.1)));
                    (self.feed.beam_at, self.feed.shot_at) = (t, t);
                    self.feed.hand.insert(held.class.clone());
                }
                Cue::Beam(Some((_, level))) if tool => self.feed.beam = self.feed.beam.map(|b| (b.0, level)),
                Cue::Shot(_) | Cue::Beam(None) if tool => {}
                Cue::Shot(strength) if layer.on_foot() && held.kind.is_gun() => {
                    let (p, by) = (shot.unwrap_or(push(0.30, 0.35, 0.05)), 0.6 + 0.4 * strength);
                    self.felt_shot(t, push((p.heavy * by).min(1.0), (p.light * by).min(1.0), p.secs), own.delay);
                    self.learn.shot(t, "weapon", tune::weapon_key(&held.class), strength, gun.at, self.r2_now);
                    self.feed.hand.insert(held.class.clone());
                    self.feed.shot_at = t;
                }
                Cue::ShipShot(strength) if !layer.on_foot() => {
                    let (p, by) = (shot.unwrap_or(push(0.20, 0.30, 0.04)), strength / 0.75);
                    self.felt_shot(t, push((p.heavy * by).min(1.0), (p.light * by).min(1.0), p.secs), own.delay);
                    if let Some(w) = ship.and_then(|s| gun::chosen(&s.weapons)) {
                        self.learn.shot(t, "gun", tune::gun_key(&w.name), strength, gun.at, self.r2_now);
                    }
                    self.feed.ship = true;
                    self.feed.shot_at = t;
                }
                Cue::Missile(size) if ship.is_some() => {
                    self.launch(t, size);
                    self.feed.missile = true;
                    self.feed.shot_at = t;
                }
                // A ship with four shield faces tells the side itself, and rightly: that is felt instead.
                Cue::Hit { side, strength, hull } if ship.is_some_and(|s| s.faces.len() != 4) => {
                    self.feed.hit = true;
                    let (k, secs) = (0.3 + 0.7 * strength, if hull { 0.16 } else { 0.09 });
                    let (heavy, light) = match side {
                        Some(Side::Left) => (k, 0.0),
                        Some(Side::Right) => (0.0, k),
                        Some(Side::Front) => {
                            self.feed.front_until = t + 0.12;
                            (k * 0.3, k * 0.3)
                        }
                        Some(Side::Back) | None => (k, k),
                    };
                    self.pushes.push((t, push(heavy, light, secs)));
                }
                Cue::Explosion(strength) => self.pushes.push((t, push(0.4 + 0.6 * strength, 0.2 + 0.5 * strength, 0.30))),
                Cue::Beam(beam) => {
                    // A gun between rounds, or empty, is no beam: from a gun only a strong reading counts.
                    self.feed.beam = beam.filter(|b| layer.on_foot() && (!held.kind.is_gun() || b.0 == Beam::Weapon && b.1 >= 0.2));
                    if self.feed.beam.is_some() {
                        self.feed.hand.insert(held.class.clone());
                        self.feed.shot_at = t;
                    }
                }
                Cue::Jump(level) => self.feed.jump = (level, t),
                Cue::Ground { rpm, speed } => self.feed.ground = (rpm, speed, t),
                // A faint tap in the grip of that foot.
                Cue::Step { right, strength } if layer.on_foot() && by > 0.0 => {
                    let tap = self.tune.feet.step(right, strength);
                    // Played ahead, the next one is the other foot's.
                    let next = self.tune.feet.step(!right, strength);
                    if self.step_beat.real(t, next) {
                        self.pushes.push((t + self.tune.sync.delay_steps, tap));
                    }
                }
                Cue::Leap { landed, strength } if layer.on_foot() => self.pushes.push((t, self.tune.feet.leap(landed, strength))),
                _ => {}
            }
            self.share(from, by);
        }
        if held.kind.beams() && t - self.feed.beam_at > more::GONE || !layer.on_foot() {
            self.feed.beam = None;
        }
    }

    /// A shot the game told, unless lead has played it already; later by your delay.
    fn felt_shot(&mut self, t: f64, p: Push, delay: f64) {
        if self.shot_beat.real(t, p) {
            self.pushes.push((t + self.tune.sync.delay_shots + delay, p));
        }
    }

    /// Lead: the next beat of a steady rhythm, a little early. Letting go of R2 stops the guesses.
    fn ahead(&mut self, t: f64, r2: u8) {
        if r2 < 30 {
            self.shot_beat.stop();
        }
        if !self.tune.sync.lead_on {
            return;
        }
        let lead = self.tune.sync.lead;
        for (beat, by) in [(&mut self.shot_beat, self.strengths.weapons), (&mut self.step_beat, self.strengths.steps)] {
            if let Some(p) = beat.due(t, lead) {
                self.pushes.push((t, push((p.heavy * by).min(1.0), (p.light * by).min(1.0), p.secs)));
            }
        }
    }

    /// Out of rounds: the gun has told its shots before, the feed is on, and a pull brings none. The trigger
    /// then goes limp, each pull is one dry click, until a reload, another gun or a shot.
    fn dry(&mut self, t: f64, held: &Held, charge: f32, fires_on: bool) -> Option<Effect> {
        let this = (held.class.clone(), held.id, held.reloads);
        if self.feed.empty.as_ref().is_some_and(|e| *e != this) {
            self.feed.empty = None;
        }
        // A charged shot goes on letting go: nothing to judge by while held.
        if !self.live || charge > 0.0 || !self.feed.hand.contains(&held.class) {
            self.feed.empty = None;
            return None;
        }
        let (pulled, since) = (self.trigger.pulled, self.trigger.since);
        let new = pulled && since != self.feed.judged;
        if self.feed.empty.is_some() {
            if self.feed.shot_at >= since && pulled {
                self.feed.empty = None;
                return None;
            }
            if new {
                self.feed.judged = since;
                self.pushes.push((t, push(0.0, 0.35, 0.02)));
            }
            return Some(Effect::Off);
        }
        // A gun that fires on: shots that stop under a held trigger. One shot a pull: a pull well after
        // the last shot (not while it still cycles) that brings none.
        let quiet = if fires_on { t - since.max(self.feed.shot_at) > 0.3 } else { t - since > 0.3 && since - self.feed.shot_at > 1.2 && self.feed.shot_at < since };
        if pulled && quiet {
            self.feed.empty = Some(this);
            self.feed.judged = since;
            self.pushes.push((t, push(0.0, 0.35, 0.02)));
            return Some(Effect::Off);
        }
        None
    }

    /// The med pen: its course starts with R2 (on yourself), L2 (on another) or Cross, the layout's quick
    /// use, also when the pen only reaches the hand a moment after that press.
    fn pen(&mut self, t: f64, in_hand: bool, pull: [u8; 2]) {
        let came_up = in_hand && !self.pen_in_hand;
        self.pen_in_hand = in_hand;
        let cross = self.buttons & !self.was & buttons::bit("cross") != 0;
        self.was = self.buttons;
        if cross {
            self.cross_at = Some(t);
        }
        let down = [pull[1] > 60, pull[0] > 60];
        let pressed = [down[0] && !self.pen_down[0], down[1] && !self.pen_down[1]];
        self.pen_down = down;
        if !in_hand || t < self.pen_busy_until {
            return;
        }
        let quick = cross || (came_up && self.cross_at.is_some_and(|at| t - at < 1.5));
        let steps = if pressed[0] || quick {
            feel::PEN.len()
        } else if pressed[1] {
            feel::PEN_ON_ANOTHER
        } else {
            return;
        };
        self.cross_at = None;
        self.pen_busy_until = t + feel::PEN_LASTS;
        self.pushes.extend(feel::PEN[..steps].iter().map(|(after, p)| (t + after, *p)));
    }

    /// In a seat: R2's feel and L2's effect.
    fn seat(&self, s: &Snapshot, ship: Option<&Ship>, layer: Layer) -> (Feel, Effect) {
        let guns = ship.is_none_or(|s| s.guns);
        let own = ship.and_then(profile);
        let base = feel::vehicle(layer, guns);
        // In anything that drives, L2 is the brake; in all else it aims and zooms.
        let ground = ship.is_some_and(|s| s.ground) && layer != Layer::Turret;
        let l2 = if !ground && ship.is_some() || layer == Layer::Turret { feel::AIM } else { Effect::Off };
        match (layer, own) {
            (Layer::Combat | Layer::Turret, _) if guns => {
                let feel = if s.armistice || ship.is_some_and(|s| s.dry) { feel::LOOSE } else { ship.and_then(|s| gun::of_ship(&s.weapons)).unwrap_or(base) };
                (feel, l2)
            }
            (Layer::Mining, _) => (Feel { crackle: true, ..base }, l2),
            (Layer::Flying | Layer::Driving | Layer::Landed, Some(p)) => {
                let brake = Effect::Resist { from: p.l2.0, force: p.l2.1 };
                (at_rest(p.r2), if ground { brake } else { l2 })
            }
            _ => (base, l2),
        }
    }

    /// Revs and speed of the ground vehicle you are in, while the game is telling them.
    fn revs(&self, t: f64) -> Option<(f32, f32)> {
        let (rpm, speed, at) = self.feed.ground;
        (at > 0.0 && t - at < 0.5).then_some((rpm, speed))
    }

    fn pull(&mut self, t: f64, feel: Feel, pull: u8) -> Effect {
        let trigger = &mut self.trigger;
        let was = trigger.pulled;
        // Let go a little below where it went off, or it would stutter there.
        trigger.pulled = feel != feel::LOOSE && if was { pull > feel.at.saturating_sub(25) } else { pull > feel.at };
        let full = if feel.charge > 0.0 { ((t - trigger.since) / f64::from(feel.charge)).clamp(0.0, 1.0) as f32 } else { 0.0 };
        // A burst's shots come by themselves once it is pulled.
        let volley = |pushes: &mut Vec<(f64, Push)>, scale: f32| {
            if let Some((shot, rate)) = feel.beat {
                pushes.extend((0..feel.burst).map(|i| (t + f64::from(i) / rate, push(shot.heavy * scale, shot.light * scale, shot.secs))));
            }
        };
        if !trigger.pulled {
            // A charged shot goes as the finger lets go.
            if was && full > 0.25 {
                if feel.burst > 0 {
                    volley(&mut self.pushes, full);
                } else if let Some(k) = feel.kick {
                    self.pushes.push((t, push(k.heavy * full, k.light * full, k.secs)));
                }
            }
            // The barrels run down.
            if was && feel.spin > 0.0 {
                self.pushes.push((t, push(0.03, 0.08, 0.5)));
            }
            return feel.rest;
        }
        if !was {
            (trigger.since, trigger.next_beat) = (t, t + f64::from(feel.spin));
            if feel.charge <= 0.0 {
                if let Some(kick) = feel.kick {
                    self.pushes.push((t, kick));
                }
                if feel.burst > 0 {
                    volley(&mut self.pushes, 1.0);
                }
                if feel.lever {
                    self.pushes.push((t + 0.25, push(0.0, 0.35, 0.025)));
                    self.pushes.push((t + 0.45, push(0.15, 0.20, 0.03)));
                }
            }
        }
        if feel.charge > 0.0 {
            let full = ((t - trigger.since) / f64::from(feel.charge)).clamp(0.0, 1.0) as f32;
            self.pushes.push((t, push(0.04 * full, 0.04 + 0.30 * full * full, 0.02)));
            let (Effect::Resist { force: low, .. }, Effect::Resist { force: high, .. }) = (feel.rest, feel.pulled) else { return feel.pulled };
            return if full >= 1.0 && feel.buzz {
                Effect::Shake { from: 2, force: 4, hz: 40 }
            } else {
                Effect::Resist { from: 2, force: low + (full * f32::from(high.saturating_sub(low))) as u8 }
            };
        }
        if t - trigger.since < f64::from(feel.spin) {
            self.pushes.push((t, push(0.06, 0.10, 0.02)));
            return feel.rest;
        }
        if let Some((beat, rate)) = feel.beat.filter(|_| feel.burst == 0) {
            if t >= trigger.next_beat {
                let k = if feel.crackle { 0.35 + 1.3 * noise(t) } else { 1.0 };
                self.pushes.push((t, push((beat.heavy * k).min(1.0), (beat.light * k).min(1.0), beat.secs)));
                // After a stall it does not catch up.
                trigger.next_beat = (trigger.next_beat + 1.0 / rate).max(t);
            }
        }
        feel.pulled
    }

    /// The scanner's ping: it winds up while held, goes on letting go, and echoes.
    fn sonar(&mut self, t: f64, r2: u8) -> Option<Effect> {
        let down = self.buttons & self.ping != 0 || (self.ping & buttons::bit("r2") != 0 && r2 >= 60);
        if down {
            let since = *self.ping_since.get_or_insert(t);
            let k = ((t - since) / 1.5).clamp(0.0, 1.0) as f32;
            self.pushes.push((t, push(0.0, 0.05 + 0.25 * k, 0.02)));
            return Some(Effect::Resist { from: 2, force: 2 + (k * 5.0) as u8 });
        }
        if let Some(since) = self.ping_since.take() {
            let k = ((t - since) / 1.5).clamp(0.2, 1.0) as f32;
            self.pushes.push((t, push(0.35 * k, 0.9 * k, 0.10)));
            self.pushes.push((t + 0.45, push(0.0, 0.40 * k, 0.07)));
            self.pushes.push((t + 0.90, push(0.0, 0.18 * k, 0.06)));
        }
        None
    }

    /// What happened since the last frame.
    fn events(&mut self, t: f64, s: &Snapshot, layer: Layer) {
        let Some(old) = self.last.take() else { return };
        if layer == Layer::NotInGame {
            return;
        }
        let mut ahead = false;
        let hits = self.strengths.hits;
        // Where the feed tells hits, they are not told twice.
        let fed = self.feed.hit && s.ship.as_ref().is_some_and(|s| s.faces.len() != 4);
        let pushes = &mut self.pushes;
        let mut at = |after: f64, heavy: f32, light: f32, secs: f64| pushes.push((t + after, push(heavy.min(1.0), light.min(1.0), secs)));
        if let (Some(a), Some(b)) = (old.health, s.health) {
            // Damage, not thirst: a clear drop at once.
            if a - b > 0.02 {
                at(0.0, 0.3 + (a - b) * 2.0, 0.4, 0.15);
            }
        }
        // Another vehicle's values say nothing about this one's.
        let (Some(a), Some(b)) = (&old.ship, &s.ship) else { return };
        if a.name != b.name {
            return;
        }
        let own = profile(b);
        let weight = own.map_or(1.0, |p| p.weight);
        if let (Some(x), Some(y), false) = (a.shields, b.shields, fed) {
            if x - y > 0.01 {
                let (heavy, light) = (0.15 + (x - y) * 1.5, (0.35 + (x - y) * 2.0).min(1.0));
                // Which side of four took it: felt on that side of the pad.
                let lost = |i: usize| if a.faces.len() == 4 && b.faces.len() == 4 { (a.faces[i] - b.faces[i]).max(0.0) } else { 0.0 };
                let (front, back, left, right) = (lost(0), lost(1), lost(2), lost(3));
                if left > right.max(front).max(back) {
                    at(0.0, heavy + 0.3, 0.0, 0.14);
                } else if right > left.max(front).max(back) {
                    at(0.0, 0.0, light + 0.2, 0.14);
                } else if back > front {
                    at(0.0, heavy + 0.25, light * 0.5, 0.14);
                } else {
                    // From ahead: both triggers as well.
                    ahead = front > back.max(left).max(right);
                    at(0.0, heavy, light, 0.12);
                }
            }
        }
        if let (Some(x), Some(y), false) = (a.health, b.health, fed) {
            if x - y > 0.002 {
                at(0.0, 0.5 + (x - y) * 4.0, 0.5, 0.25);
            }
        }
        for (was, is) in [(a.gear, b.gear), (a.vtol, b.vtol)] {
            if was != is && was.is_some() {
                let locked = [Gear::Deployed as i32, Gear::Retracted as i32].iter().any(|g| is == Some(*g));
                if locked {
                    at(0.0, 0.45 * weight, 0.2, 0.12);
                } else {
                    at(0.0, 0.12 * weight, 0.25, 0.25);
                }
            }
        }
        if !a.landed && b.landed {
            // By how fast it came down, and how much came down.
            at(0.0, (0.35 + a.fall * 0.08) * weight, 0.2, 0.25);
        }
        let jumps = |s: &Ship| s.quantum == Quantum::Traveling as i32;
        if jumps(a) != jumps(b) {
            at(0.0, 1.0, 0.6, if jumps(b) { 0.7 } else { 0.4 });
        }
        if a.calibration < 0.999 && b.calibration >= 0.999 {
            at(0.0, 0.0, 0.55, 0.05);
            at(0.14, 0.0, 0.55, 0.05);
        }
        if a.quantum == Quantum::Cooldown as i32 && b.quantum == Quantum::Idle as i32 {
            at(0.0, 0.15, 0.3, 0.06);
        }
        if !a.boosting && b.boosting {
            let k = own.map_or(push(0.4, 0.4, 0.25), |p| p.boost_kick);
            at(0.0, k.heavy, k.light, k.secs);
        }
        if a.engines_off != b.engines_off {
            if b.engines_off {
                // Winding down.
                at(0.0, 0.40, 0.10, 0.15);
                at(0.25, 0.20, 0.0, 0.25);
                at(0.60, 0.09, 0.0, 0.30);
            } else {
                // Two clicks, then it catches.
                at(0.0, 0.0, 0.60, 0.04);
                at(0.18, 0.0, 0.60, 0.04);
                at(0.40, 0.25 * weight, 0.10, 0.25);
                at(0.66, 0.45 * weight, 0.20, 0.30);
            }
        }
        if a.weapons_off != b.weapons_off {
            at(0.0, 0.2, 0.5, 0.05);
            if !b.weapons_off {
                at(0.11, 0.3, 0.7, 0.05);
            }
        }
        if a.shields_off != b.shields_off {
            if b.shields_off {
                at(0.0, 0.3, 0.1, 0.35);
            } else {
                at(0.0, 0.0, 0.2, 0.08);
                at(0.12, 0.0, 0.35, 0.08);
                at(0.24, 0.1, 0.55, 0.10);
            }
        }
        if a.master != b.master && a.master != 0 {
            at(0.0, 0.15, 0.40, 0.10);
        }
        if a.spooling && !b.spooling {
            at(0.0, 0.65, 0.30, 0.10);
        }
        if old.mode != s.mode {
            match Mode::try_from(s.mode) {
                Ok(Mode::Scanning) => {
                    at(0.0, 0.0, 0.45, 0.05);
                    at(0.20, 0.0, 0.25, 0.05);
                }
                Ok(Mode::Mining | Mode::Salvage | Mode::Refuel) => at(0.0, 0.40, 0.10, 0.15),
                Ok(Mode::Missile) => at(0.0, 0.20, 0.60, 0.10),
                Ok(Mode::Combat) => at(0.0, 0.25, 0.45, 0.06),
                Ok(Mode::Flight) => at(0.0, 0.0, 0.30, 0.05),
                _ => {}
            }
        }
        let used = |was: Option<u32>, is: Option<u32>| matches!((was, is), (Some(x), Some(y)) if y < x);
        if used(a.decoys, b.decoys) {
            // Flares: two pops.
            at(0.0, 0.55, 0.75, 0.05);
            at(0.13, 0.45, 0.65, 0.05);
        }
        if used(a.noise, b.noise) {
            // Chaff: a hiss.
            at(0.0, 0.10, 0.55, 0.45);
        }
        if a.decoupled != b.decoupled || a.cruise != b.cruise {
            at(0.0, 0.0, 0.50, 0.04);
        }
        if let (Some(x), Some(y)) = (a.hydrogen, b.hydrogen) {
            if x < 0.995 && y >= 0.995 {
                // Full: a knock.
                at(0.0, 0.70, 0.2, 0.10);
            }
        }
        if ahead && hits > 0.0 {
            self.feed.front_until = t + 0.12;
        }
    }

    /// What goes on all the time.
    fn steadily(&mut self, t: f64, s: &Snapshot, ship: Option<&Ship>, layer: Layer) -> [f32; 2] {
        if matches!(layer, Layer::NotInGame | Layer::Menu | Layer::Down) {
            (self.missile_since, self.approach, self.pull_up) = (None, None, None);
            return [0.0; 2];
        }
        let from = self.pushes.len();
        // Your heart as the game has it: all of it when you are hurt, and rising as you run yourself out of breath.
        // At rest it beats 60 times a minute, after a sprint about 145.
        let hurt = s.health.is_some_and(|h| h < 0.4);
        let heart = if hurt { self.strengths.alerts } else { 0.55 * ((s.heart - 105.0) / 40.0).clamp(0.0, 1.0) * self.strengths.body };
        if heart > 0.05 && s.heart > 20.0 && t >= self.next_heart {
            let beat = 60.0 / f64::from(s.heart.min(200.0));
            self.pushes.push((t, Push { heavy: 0.35, light: 0.0, secs: 0.06 }));
            self.pushes.push((t + beat * 0.3, Push { heavy: 0.2, light: 0.0, secs: 0.05 }));
            self.next_heart = t + beat;
        }
        self.share(from, heart);
        let mut m = [0.0f32; 2];
        let mut add = |heavy: f32, light: f32| m = [m[0].max(heavy), m[1].max(light)];
        // Short of air you hear yourself breathe: heavier and slower the less there is.
        let short = s.oxygen.filter(|o| *o > 0.0 && s.place != Place::Seat).map_or(0.0, |o| ((0.5 - o) / 0.4).clamp(0.0, 1.0));
        let since = (t - self.breath.1).clamp(0.0, 0.5);
        self.breath = if short > 0.0 { ((self.breath.0 + since / (3.0 + 2.2 * f64::from(short))).fract(), t) } else { (0.0, t) };
        if short > 0.0 {
            // In over two fifths of it, out over the next two, then a rest.
            let k = self.breath.0;
            let swell = |k: f64| (0.5 - 0.5 * (k * std::f64::consts::TAU).cos()) as f32;
            let (heavy, light) = if k < 0.4 { (0.5, 1.0) } else if k < 0.8 { (1.0, 0.2) } else { (0.0, 0.0) };
            let force = (0.10 + 0.20 * short) * swell((k % 0.4) / 0.4) * self.strengths.body.min(2.0);
            add(force * heavy, force * light * 0.8);
        }
        if layer == Layer::Eva {
            // Thrusters, while the stick or a paddle asks for them.
            // Both paddles together look round and push nothing.
            let paddles = buttons::bit("back-left") | buttons::bit("back-right");
            let thrust = ["ls-up", "ls-down", "ls-left", "ls-right"].iter().any(|b| self.buttons & buttons::bit(b) != 0) || (self.buttons & paddles).count_ones() == 1;
            if thrust {
                add(0.0, 0.06 + 0.07 * noise(t));
            }
        }
        if let Some((kind, level)) = self.feed.beam.filter(|_| layer.on_foot()) {
            match kind {
                // Its hum is the load's (`loaded`).
                Beam::Tractor => {}
                Beam::Weapon => add(0.22 * level, 0.30 * level),
            }
        }
        let (jump, at) = self.feed.jump;
        if jump > 0.02 && t - at < 0.3 {
            add(0.6 * jump, 0.35 * jump);
        }
        let Some(ship) = ship else {
            (self.missile_since, self.approach, self.pull_up) = (None, None, None);
            return m;
        };
        let own = profile(ship);
        // Like a parking sensor: quicker the nearer the ground is.
        self.approach = self.landing.step(t, Some(ship));
        let ticks = self.approach.and_then(|a| a.every());
        self.pull_up = self.ground.step(t, Some(ship));
        if self.pull_up.is_some() && self.strengths.pullup > 0.0 && t >= self.next_pull {
            // Two hard blows, left then right, again and again: nothing else feels like it.
            let by = self.strengths.pullup;
            self.pushes.push((t, push((0.9 * by).min(1.0), 0.0, 0.11)));
            self.pushes.push((t + 0.13, push(0.0, (1.0 * by).min(1.0), 0.11)));
            self.next_pull = t + 0.36;
        }
        // The warning says more than the ticks.
        if let Some(every) = ticks.filter(|_| t >= self.next_tick && self.pull_up.is_none()) {
            let near = 1.0 - (every as f32 - 0.1);
            // Long and hard enough for the motors to get going, and to stand out.
            let by = |v: f32| (v * self.strengths.landing).min(1.0);
            self.pushes.push((t, push(by(0.40 + 0.30 * near), by(0.55 + 0.35 * near), 0.08)));
            self.next_tick = t + every;
            self.landing_tick = true;
            self.ticked = t;
        }
        let jumping = ship.quantum == Quantum::Traveling as i32;
        let uneven = 1.0 + own.map_or(0.0, |p| p.rattle) * (noise(t) - 0.5) * 1.6;
        // The engines. A ground vehicle has a pedal for that (`step`), and in a jump there is the drive.
        if let Some(p) = own.filter(|_| !ship.ground || ship.hover) {
            let work = hum::Work { running: !ship.engines_off && !jumping, landed: ship.landed, speed: ship.speed, boost: if ship.boosting { ship.boost.max(0.5) } else { 0.0 }, g: ship.g, cruise: self.strengths.cruise };
            let mut mine = self.tune.hum(&ship.class);
            mine.strength *= self.strengths.engine;
            let [heavy, light] = self.hum.step(t, p.engine, mine, work);
            add(heavy, light);
        }
        let from = self.pushes.len();
        // Ready to jump: two short taps, and again every three seconds until you go, felt without looking.
        if ship.quantum_ready() {
            if t >= self.next_ready {
                self.pushes.extend([0.0, 0.18].map(|after| (t + after, push(0.5, 0.6, 0.08))));
                self.next_ready = t + 3.0;
            }
        } else {
            self.next_ready = 0.0;
        }
        if ship.missile {
            // Faster the longer it is on its way.
            let since = *self.missile_since.get_or_insert(t);
            if t >= self.next_warning {
                self.pushes.push((t, push(0.45, 0.70, 0.06)));
                self.next_warning = t + 1.0 / (2.5 + (t - since)).min(8.0);
                self.sound(crate::speaker::Sound::Missile);
            }
        } else {
            self.missile_since = None;
        }
        self.share(from, self.strengths.alerts);
        if ship.proximity && !ship.landed && ticks.is_none() && t >= self.next_near {
            self.pushes.push((t, push(0.0, 0.30, 0.04)));
            self.next_near = t + 0.6;
        }
        if ship.boosting {
            let (heavy, light) = own.map_or((0.28, 0.08), |p| p.boost_hum);
            // Running dry, it stutters.
            let dry = ship.boost_left.is_some_and(|b| b < 0.1) && (t * 9.0) as i64 % 2 == 0;
            if !dry {
                add((0.4 + 0.6 * ship.boost) * heavy * uneven, ship.boost * light * uneven);
            }
        }
        // Up to 2.5 G is ordinary flight.
        add((ship.g - 2.5).clamp(0.0, 8.0) * 0.05, 0.0);
        // Air rushing by: denser and faster is stronger.
        let rush = (ship.air * ship.speed * ship.speed / 120_000.0).min(1.0);
        if !ship.landed && rush > 0.05 {
            add(0.0, 0.16 * rush * uneven * self.hum.quiet_or_full());
        }
        if self.wind && !ship.landed {
            // In steady flight it stays, but calmer.
            let blow = gust(t) * (0.5 + 0.5 * self.hum.quiet_or_full());
            add((0.42 * rush * blow).max(0.45 * ship.shaker * uneven), 0.18 * rush * blow);
        }
        if ship.gunfire > 0.02 {
            add(0.6 * ship.gunfire, 0.5 * ship.gunfire);
        }
        if ship.spooling {
            add(0.07, 0.10);
        }
        let by = self.strengths.vehicle;
        if layer == Layer::Refuel && ship.hydrogen.is_some_and(|h| h < 0.995) {
            add(0.05 + 0.10 * noise(t * 0.13), 0.04);
        }
        if jumping {
            // Strong as it takes hold, gone once you are under way.
            let left = 1.0 - ((t - self.more.jump_since) / 8.0).clamp(0.0, 1.0) as f32;
            add(0.35 * left, 0.20 * left);
        } else if ship.spool > 0.02 && ship.spool < 0.999 {
            add(0.04 + 0.22 * ship.spool * ship.spool, 0.14 * ship.spool);
        }
        let brake = self.braking(t, ship, layer);
        add(brake, brake * 0.3);
        m = m.map(|v| v * by.min(1.5));
        // Between the ticks of a landing it goes almost still, or they drown.
        if ticks.is_some() && self.strengths.landing > 0.0 {
            m = m.map(|v| v * 0.25);
        }
        // A warning or a hit is not to be drowned: the rest steps back.
        if ship.missile || self.pushes.iter().any(|(at, p)| t >= *at && t < at + p.secs && p.heavy.max(p.light) > 0.5) {
            m = [0.0; 2];
        }
        m
    }
}

/// Shields in a ship, health on foot; a missile flashes over both.
fn colour(t: f64, s: &Snapshot, ship: Option<&Ship>, layer: Layer) -> Option<[u8; 3]> {
    if layer == Layer::NotInGame {
        return None;
    }
    if let Some(ship) = ship {
        if ship.missile {
            // Under three flashes a second, for eyes that cannot take more.
            return Some(if (t * 5.0) as i64 % 2 == 0 { [255, 0, 0] } else { [0, 0, 0] });
        }
        if ship.quantum_ready() {
            return Some(if (t * 2.0).fract() < 0.5 { [0, 255, 80] } else { [0, 70, 25] });
        }
        if let Some(level) = ship.shields {
            return Some(blend(level, [255, 0, 0], [255, 110, 0], [0, 80, 255]));
        }
        if let Some(level) = ship.health {
            return Some(blend(level, [255, 0, 0], [255, 110, 0], [0, 80, 255]));
        }
    }
    s.health.map(|h| {
        if h < 0.5 && t.fract() < 0.5 {
            return [255, 0, 0];
        }
        blend(h, [255, 0, 0], [255, 140, 0], [0, 200, 60])
    })
}

fn blend(level: f32, low: [u8; 3], mid: [u8; 3], high: [u8; 3]) -> [u8; 3] {
    let (a, b, k) = if level < 0.5 { (low, mid, level * 2.0) } else { (mid, high, level * 2.0 - 1.0) };
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8)
}
