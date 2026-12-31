//! One telemetry frame, cut down to what this app uses, with the game's oddities taken out.

use sc_telemetry_proto::v1::{self as v1, vehicle_annunciator::AnnunciatorState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Foot,
    Eva,
    Seat,
}

pub use v1::{ActorCrewRole as Role, ActorOperatorMode as Mode, QuantumTravelState as Quantum, VehicleComponentDeploymentState as Gear};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ship {
    pub name: String,
    pub ground: bool,
    /// A hover bike: flown like a ship, though the game counts it with the ground.
    pub hover: bool,
    pub landed: bool,
    pub gear: Option<i32>,
    pub speed: f32,
    pub fall: f32,
    /// Metres of nothing below the ship's radar; `None` where there is no ground.
    pub height: Option<f32>,
    pub air: f32,
    pub g: f32,
    pub boost: f32,
    pub boosting: bool,
    pub boost_left: Option<f32>,
    pub hydrogen: Option<f32>,
    /// The quantum drive's own tank; `None` without such a drive.
    pub quantum_fuel: Option<f32>,
    /// Metres above the sea, only near a planet; and metres a second upwards, below zero when sinking.
    pub above_sea: Option<f32>,
    pub climb: f32,
    pub shields: Option<f32>,
    pub health: Option<f32>,
    pub quantum: i32,
    pub spool: f32,
    pub missile: bool,
    /// Guns have power, and at least one could fire.
    pub guns: bool,
    /// The game's class name, like "AEGS_Gladius".
    pub class: String,
    /// 1 navigation, 2 combat flight, 3 stealth; 0 unknown.
    pub master: i32,
    /// Still on its way into that mode.
    pub spooling: bool,
    pub engines_off: bool,
    pub weapons_off: bool,
    pub shields_off: bool,
    /// The power plants, where the craft tells of its power at all.
    pub power: Option<bool>,
    /// What sends out a signature and can be switched off: shields, sensors, coolers, life support, guns.
    pub runs: [bool; 5],
    /// Degrees of the compass, only where there is one: near a planet.
    pub heading: Option<f32>,
    /// How hard the air shakes the stick, 0 to 1.
    pub shaker: f32,
    pub weapons: Vec<Weapon>,
    pub decoys: Option<u32>,
    pub noise: Option<u32>,
    /// The lights outside.
    pub lights: bool,
    /// Shield faces: front, back, left, right; or front, back; or one.
    pub faces: Vec<f32>,
    pub calibration: f32,
    pub decoupled: bool,
    pub cruise: bool,
    pub vtol: Option<i32>,
    pub proximity: bool,
    /// The game's own recoil, 0 to 1, when it gives one.
    pub gunfire: f32,
    /// Seconds until a jump arrives and metres left, while travelling.
    pub eta: Option<f32>,
    pub distance: Option<f64>,
    pub destination: String,
    /// None of the chosen guns could fire now.
    pub dry: bool,
    /// The name of the gun group now chosen.
    pub group: String,
    /// Any door open; `None` for a craft without doors.
    pub doors: Option<bool>,
    /// Wings or the like: a deployment state.
    pub wings: Option<i32>,
    /// What the setup menu switches, by its rows' names, as far as the game says.
    pub set: Vec<(&'static str, bool)>,
    /// Light amplification, the "lamp".
    pub lamp: Option<bool>,
    /// The ten warning lamps as the game has them, power first.
    pub lamps: [i32; 10],
}

impl Ship {
    /// How far the drive is with a jump's two steps, in tens; nothing before it moves, and nothing once it
    /// waits for you. Blocked or too near, calibration stays at nothing.
    pub fn on_the_way(&self) -> Option<String> {
        // With no target the drive idles spooled and not calibrated; on its way it may still read idle.
        let going = self.quantum == Quantum::Aligning as i32 || self.quantum == Quantum::Idle as i32 && (0.005..0.995).contains(&self.calibration);
        if !going || self.nav() != Some(true) || self.quantum_ready() {
            return None;
        }
        let (word, v) = if self.spool < 0.995 { ("Spooling", self.spool) } else { ("Calibrating", self.calibration) };
        let tens = (v * 10.0) as u32 * 10;
        (tens > 0).then(|| format!("{word} {tens}%"))
    }

    pub fn nav(&self) -> Option<bool> {
        // 1 is NAV, 2 SCM, 0 not said.
        (self.master != 0).then_some(self.master == 1)
    }

    /// NAV, lined up on a target, spooled and calibrated: the drive waits for your press. Spool and
    /// calibration alone can stay full after a jump, with nowhere it would go: `Drive` tells the two apart.
    pub fn quantum_ready(&self) -> bool {
        self.nav() == Some(true) && self.spool >= 0.995 && self.calibration >= 0.995 && self.quantum == Quantum::Aligning as i32
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weapon {
    pub name: String,
    pub powered: bool,
    /// In the group now chosen.
    pub selected: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub in_game: bool,
    pub menu: bool,
    pub place: Place,
    pub role: i32,
    /// The seat's own name, empty on foot.
    pub seat: String,
    pub mode: i32,
    pub armistice: bool,
    /// 0 to 1; `None` when the game gives none.
    pub health: Option<f32>,
    pub heart: f32,
    /// 0 to 1, as above.
    pub oxygen: Option<f32>,
    pub hunger: Option<f32>,
    pub thirst: Option<f32>,
    /// Drugs in the blood: 0 sober, 2 intoxicated, 3 overdosed.
    pub drugs: i32,
    /// Whether the air here can be breathed without a helmet.
    pub breathable: Option<bool>,
    pub crime: u32,
    /// Degrees Celsius outside the suit and of your body, the latter with how warm it is when all is well.
    pub outside: Option<f32>,
    pub warmth: Option<(f32, f32)>,
    pub radiation: f32,
    /// Where you are, the outermost first, as the game names it. Empty while it does not say.
    pub places: Vec<String>,
    /// Whose law holds here; `None` for nobody's, or while the place is not known.
    pub law: Option<String>,
    /// Your own handle, to tell your name in the log from another's. Never shown or written anywhere.
    pub handle: String,
    /// aUEC on your account.
    pub money: Option<i64>,
    /// What happened since the last frame.
    pub events: Events,
    pub ship: Option<Ship>,
}

/// Things that happen once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Events {
    pub died: bool,
    pub downed: bool,
    pub respawned: bool,
    pub seated: bool,
    pub left: bool,
}

/// The game sends f32::MAX where it has no value.
fn real(v: f32) -> f32 {
    if v.is_finite() && v.abs() < 1e30 { v } else { 0.0 }
}

fn part(v: f32) -> f32 {
    real(v).clamp(0.0, 1.0)
}

pub fn read(f: &v1::TelemetryStreamResponse) -> Snapshot {
    let game = f.game.clone().unwrap_or_default();
    let mut s = Snapshot {
        in_game: game.state == v1::GameState::InGame as i32 && f.actor.is_some(),
        menu: game.menu_open,
        ..Snapshot::default()
    };
    if let Some(actor) = &f.actor {
        if let Some(v) = &actor.vitals {
            s.heart = real(v.heart_rate);
            let share = |g: &Option<v1::Gauge>| g.as_ref().filter(|g| real(g.max) > 0.0).map(|g| part(g.current / g.max));
            s.health = share(&v.health);
            (s.oxygen, s.hunger, s.thirst) = (share(&v.oxygen), share(&v.hunger), share(&v.thirst));
            s.drugs = v.intoxication_level;
            s.warmth = v.body_temperature.as_ref().filter(|g| real(g.max) > 20.0).map(|g| (real(g.current), real(g.max)));
        }
        if let Some(e) = &actor.environment {
            s.outside = Some(e.external_temperature).filter(|t| t.is_finite() && (-273.2..5_000.0).contains(t));
            s.radiation = real(e.ambient_radiation_rate).max(0.0);
        }
        s.breathable = actor.environment.as_ref().map(|e| e.breathable_atmosphere);
        if let Some(a) = &actor.state {
            s.place = match v1::ActorLocomotionState::try_from(a.locomotion) {
                Ok(v1::ActorLocomotionState::Eva) => Place::Eva,
                Ok(v1::ActorLocomotionState::Seated) => Place::Seat,
                _ => Place::Foot,
            };
            s.role = a.crew_role;
            s.crime = a.crime_stat;
            s.seat = a.seat_name.clone();
            s.mode = a.operator_mode.unwrap_or(0);
            s.armistice = a.location.as_ref().is_some_and(|l| l.armistice_zone);
            if let Some(l) = &a.location {
                let name = |n: &v1::LocationName| if n.display_name.is_empty() { n.id.clone() } else { n.display_name.clone() };
                s.places = l.hierarchy.iter().map(name).filter(|n| !n.is_empty()).collect();
                s.law = l.jurisdiction.as_ref().map(name).filter(|n| !n.is_empty());
            }
            s.money = Some(a.uec_balance).filter(|m| *m > 0);
            s.handle = a.player_name.clone();
        }
    }
    for e in f.events.iter().flat_map(|e| &e.events) {
        use v1::game_event::GameEventType::*;
        let e = e.r#type;
        s.events.died |= e == ActorDead as i32;
        s.events.downed |= e == ActorDowned as i32;
        s.events.respawned |= e == ActorRespawn as i32;
        s.events.seated |= e == ActorEnterSeat as i32;
        s.events.left |= e == ActorLeaveSeat as i32;
    }
    s.ship = f.vehicle.as_ref().and_then(|v| v.state.as_ref()).map(|v| {
        let flight = v.flight.unwrap_or_default();
        let (state, dials) = (flight.state.unwrap_or_default(), flight.instruments);
        let d = dials.unwrap_or_default();
        let boost = d.boost;
        let quantum = v.quantum_travel.clone().unwrap_or_default();
        // Speed and the like stand still during a jump, so there they say nothing.
        let jumps = quantum.state == Quantum::Traveling as i32;
        let warns = |w: i32| {
            [AnnunciatorState::MinorFlashing, AnnunciatorState::MinorOn, AnnunciatorState::MajorFlashing, AnnunciatorState::MajorOn]
                .iter()
                .any(|s| w == *s as i32)
        };
        let missile = v.annunciators.as_ref().is_some_and(|a| warns(a.misl));
        let master = v.master_mode.unwrap_or_default();
        let settings = flight.settings.unwrap_or_default();
        let count = |kind: v1::countermeasures::CountermeasureType| {
            f.weapons.as_ref().and_then(|w| w.countermeasures.iter().find(|c| c.r#type == kind as i32).map(|c| c.amount))
        };
        let guns = f.weapons.as_ref().map(|w| w.weapons.as_slice()).unwrap_or(&[]);
        Ship {
            name: v.name.clone(),
            ground: v.r#type == v1::VehicleType::Ground as i32 || v.r#type == v1::VehicleType::Gravlev as i32,
            hover: v.r#type == v1::VehicleType::Gravlev as i32,
            landed: state.is_landed,
            gear: state.gear,
            speed: if jumps { 0.0 } else { real(d.speed) },
            fall: (-real(d.vertical_speed_indicator)).max(0.0),
            height: Some(d.radar_altitude).filter(|h| h.is_finite() && *h > 0.0 && *h < 1e6 && !jumps),
            air: real(d.atmospheric_density).max(0.0),
            g: d.g_meter.as_ref().map_or(0.0, |g| real(g.current).abs()),
            boost: boost.as_ref().map_or(0.0, |b| part(b.output)),
            boosting: boost.as_ref().is_some_and(|b| b.engaged),
            boost_left: boost.as_ref().map(|b| part(b.reserves)),
            // A ship that is switched off reads nothing in either tank.
            hydrogen: dials.is_some().then(|| part(d.hydrogen_fuel)).filter(|h| *h > 0.0 || d.quantum_fuel.is_some()),
            quantum_fuel: d.quantum_fuel.filter(|q| q.is_finite() && *q < 1e30).map(part),
            above_sea: d.altitude.filter(|a| a.is_finite() && a.abs() < 1e7 && !jumps),
            climb: if jumps { 0.0 } else { real(d.vertical_speed_indicator) },
            shields: v.shields.as_ref().map(|s| part(s.level)),
            health: v.health.map(part),
            quantum: quantum.state,
            spool: part(quantum.spool_ratio),
            missile,
            guns: v.power.as_ref().is_none_or(|p| p.weapons) && (guns.is_empty() || guns.iter().any(|w| w.is_powered)),
            class: v.class_name.clone(),
            master: master.mode,
            spooling: master.mode != 0 && !master.spooled,
            engines_off: v.power.as_ref().is_some_and(|p| !p.engines),
            weapons_off: v.power.as_ref().is_some_and(|p| !p.weapons),
            shields_off: v.power.as_ref().is_some_and(|p| !p.shield_generators),
            power: v.power.as_ref().map(|p| p.powerplants),
            runs: v.power.as_ref().map_or([true; 5], |p| [p.shield_generators, p.sensors, p.coolers, p.life_support, p.weapons]),
            heading: dials.is_some().then_some(d.heading).filter(|h| h.is_finite() && (0.0..=360.0).contains(h) && (d.altitude.is_some() || d.atmospheric_density > 0.0)),
            shaker: f.force_feedback.as_ref().map_or(0.0, |x| part(x.stick_shaker)),
            weapons: guns.iter().map(|w| Weapon { name: w.name.clone(), powered: w.is_powered, selected: w.contained_in_preset }).collect(),
            decoys: count(v1::countermeasures::CountermeasureType::Decoy),
            noise: count(v1::countermeasures::CountermeasureType::Noise),
            lights: v.lights_enabled,
            faces: v.shields.as_ref().map_or_else(Vec::new, |s| s.faces.iter().map(|f| part(*f)).collect()),
            calibration: part(quantum.calibration_ratio),
            decoupled: settings.ifcs_coupled.as_ref().is_some_and(|a| a.enabled && !a.active),
            cruise: settings.ifcs_cruise_mode.as_ref().is_some_and(|a| a.active),
            vtol: state.vtol,
            group: f.weapons.as_ref().map(|w| w.preset_name.clone()).unwrap_or_default(),
            doors: v.doors.as_ref().filter(|d| d.open_state != 0).map(|d| d.open_state == v1::vehicle_door_state::DoorOpenState::Opened as i32),
            wings: state.transformation,
            set: {
                let assist = |a: &Option<v1::Availability>| a.as_ref().filter(|a| a.enabled).map(|a| a.active);
                let guns = f.weapons.as_ref().and_then(|w| w.settings);
                [
                    ("aim assist (ESP)", assist(&settings.ifcs_esp)),
                    ("gravity hold", assist(&settings.ifcs_gravity_compensation)),
                    ("proximity assist", assist(&settings.ifcs_proximity_assist)),
                    ("lag pips", guns.map(|g| g.use_lag_pips)),
                    ("staggered fire", guns.map(|g| g.staggered_fire)),
                    ("precision lines", guns.map(|g| g.precision_lines)),
                ]
                .into_iter()
                .filter_map(|(name, on)| Some((name, on?)))
                .collect()
            },
            lamp: flight.settings.map(|s| s.flight_light_amplification),
            lamps: v.annunciators.as_ref().map_or([0; 10], |a| [a.pwr, a.wpn, a.thr, a.shld, a.cool, a.qdrv, a.radr, a.prox, a.hit, a.misl]),
            proximity: v.annunciators.as_ref().is_some_and(|a| warns(a.prox)),
            gunfire: f.force_feedback.as_ref().map_or(0.0, |x| part(x.gunfire)),
            eta: quantum.eta_seconds.filter(|e| e.is_finite() && *e >= 0.0 && *e < 86_400.0),
            distance: quantum.remaining_distance_m.filter(|d| d.is_finite() && *d >= 0.0),
            destination: quantum.destination.as_ref().map(|d| d.display_name.clone()).unwrap_or_default(),
            dry: guns.iter().any(|w| w.contained_in_preset) && !guns.iter().any(|w| w.contained_in_preset && w.ready_to_fire),
        }
    });
    s
}
