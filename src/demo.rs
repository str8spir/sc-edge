//! Every feel by itself, without the game. The D-pad goes from one to the next.

use crate::buttons::{self, Buttons};
use crate::gamelog::Held;
use crate::item::classify;
use crate::snapshot::{Gear, Mode, Place, Quantum, Role, Ship, Snapshot, Weapon};

/// A scene's events come round again after this many seconds.
pub const ROUND: f64 = 8.0;

#[derive(Clone, Copy)]
pub enum Kind {
    /// In a ship's seat: its class name.
    Ship(&'static str),
    /// Guns selected, by the name the game would show.
    Gun(&'static str),
    /// Something in the hand, by its class name.
    Item(&'static str),
    Action(Action),
}

#[derive(Clone, Copy)]
pub enum Action {
    Power,
    Master,
    Scan,
    Countermeasures,
    ShieldSides,
    Hurt,
    Missile,
    Quantum,
    Mining,
    Salvage,
    Refuel,
    ZeroG,
    Landing,
    PullUp,
    Breath,
    Sprint,
}

pub struct Scene {
    pub group: &'static str,
    pub name: &'static str,
    pub kind: Kind,
}

const fn scene(group: &'static str, name: &'static str, kind: Kind) -> Scene {
    Scene { group, name, kind }
}

const SHIP: &str = "Ships";
const GUN: &str = "Ship guns";
const HAND: &str = "Hand guns";
const TOOL: &str = "Tools";
const ACT: &str = "Actions";

pub const SCENES: &[Scene] = &[
    scene(SHIP, "Snub: Merlin", Kind::Ship("KRIG_P52_Merlin")),
    scene(SHIP, "Light fighter: Gladius", Kind::Ship("AEGS_Gladius")),
    scene(SHIP, "Heavy fighter: Hornet", Kind::Ship("ANVL_Hornet_F7C_Mk2")),
    scene(SHIP, "Racer: 350r", Kind::Ship("ORIG_350r")),
    scene(SHIP, "Civilian, smooth: 300i", Kind::Ship("ORIG_300i")),
    scene(SHIP, "Civilian, rattly: Cutter", Kind::Ship("DRAK_Cutter")),
    scene(SHIP, "Gunship: Cutlass", Kind::Ship("DRAK_Cutlass_Black")),
    scene(SHIP, "Hauler: C2", Kind::Ship("CRUS_Starlifter_C2")),
    scene(SHIP, "Capital: Polaris", Kind::Ship("RSI_Polaris")),
    scene(SHIP, "Industrial: Prospector", Kind::Ship("MISC_Prospector")),
    scene(SHIP, "Ground: Cyclone", Kind::Ship("TMBL_Cyclone")),
    scene(SHIP, "Tank: Nova", Kind::Ship("TMBL_Nova")),
    scene(SHIP, "Hover bike: Nox", Kind::Ship("XIAN_Nox")),
    scene(GUN, "Laser repeater", Kind::Gun("Laser Repeater")),
    scene(GUN, "Laser cannon", Kind::Gun("Laser Cannon")),
    scene(GUN, "Ballistic repeater", Kind::Gun("Ballistic Repeater")),
    scene(GUN, "Ballistic gatling", Kind::Gun("Gatling")),
    scene(GUN, "Ballistic cannon", Kind::Gun("Ballistic Cannon")),
    scene(GUN, "Scattergun", Kind::Gun("Scattergun")),
    scene(GUN, "Distortion", Kind::Gun("Distortion Repeater")),
    scene(GUN, "Neutron", Kind::Gun("Neutron Cannon")),
    scene(GUN, "Plasma", Kind::Gun("Plasma Cannon")),
    scene(GUN, "Tachyon: hold, let go", Kind::Gun("Tachyon Cannon")),
    scene(GUN, "Mass driver: hold, let go", Kind::Gun("Mass Driver")),
    scene(GUN, "Rockets", Kind::Gun("Rocket Pod")),
    scene(GUN, "Laser repeater, size 1", Kind::Gun("Laser Repeater_S1")),
    scene(GUN, "Laser repeater, size 5", Kind::Gun("Laser Repeater_S5")),
    scene(GUN, "Ballistic cannon, size 1", Kind::Gun("Ballistic Cannon_S1")),
    scene(GUN, "Ballistic cannon, size 5", Kind::Gun("Ballistic Cannon_S5")),
    scene(GUN, "Scattergun, size 5", Kind::Gun("Scattergun_S5")),
    scene(HAND, "Pistol", Kind::Item("behr_pistol_ballistic_01")),
    scene(HAND, "Laser pistol", Kind::Item("klwe_pistol_energy_01")),
    scene(HAND, "Arc pistol", Kind::Item("lbco_pistol_energy_01")),
    scene(HAND, "SMG", Kind::Item("gmni_smg_ballistic_01")),
    scene(HAND, "Beam SMG", Kind::Item("volt_smg_energy_01")),
    scene(HAND, "Rifle", Kind::Item("behr_rifle_ballistic_01")),
    scene(HAND, "Laser rifle", Kind::Item("klwe_rifle_energy_01")),
    scene(HAND, "Machine gun", Kind::Item("behr_lmg_ballistic_01")),
    scene(HAND, "Shotgun", Kind::Item("behr_shotgun_ballistic_01")),
    scene(HAND, "Sniper, L2 aims", Kind::Item("behr_sniper_ballistic_01")),
    scene(HAND, "Charge sniper: hold, let go", Kind::Item("volt_sniper_energy_01")),
    scene(HAND, "Railgun: hold, let go", Kind::Item("apar_special_ballistic_01")),
    scene(HAND, "Launcher", Kind::Item("behr_glauncher_ballistic_01")),
    scene(HAND, "Crossbow", Kind::Item("utfl_crossbow_ballistic_01")),
    scene(HAND, "Grenade: click at the end", Kind::Item("behr_gren_frag_01")),
    scene(TOOL, "Medical gun", Kind::Item("crlf_medgun_01")),
    scene(TOOL, "Med pen: R2 self, L2 other", Kind::Item("crlf_consumable_healing_01")),
    scene(TOOL, "Tractor beam", Kind::Item("grin_tractor_01")),
    scene(TOOL, "Salvage tool", Kind::Item("grin_salvage_01")),
    scene(TOOL, "Mining tool", Kind::Item("grin_multitool_01_mining")),
    scene(TOOL, "Cutter", Kind::Item("grin_multitool_01_cutter")),
    scene(TOOL, "Extinguisher", Kind::Item("kegr_fire_extinguisher_01")),
    scene(ACT, "Power off, then on", Kind::Action(Action::Power)),
    scene(ACT, "Master mode change", Kind::Action(Action::Master)),
    scene(ACT, "Scan: hold R2, let go to ping", Kind::Action(Action::Scan)),
    scene(ACT, "Decoy, then noise", Kind::Action(Action::Countermeasures)),
    scene(ACT, "Shield hit: left, right, back", Kind::Action(Action::ShieldSides)),
    scene(ACT, "Hurt: heartbeat", Kind::Action(Action::Hurt)),
    scene(ACT, "Out of breath: heartbeat", Kind::Action(Action::Sprint)),
    scene(ACT, "Little oxygen: breath", Kind::Action(Action::Breath)),
    scene(ACT, "Landing: ticks", Kind::Action(Action::Landing)),
    scene(ACT, "Pull up: a dive", Kind::Action(Action::PullUp)),
    scene(ACT, "Missile coming", Kind::Action(Action::Missile)),
    scene(ACT, "Quantum jump", Kind::Action(Action::Quantum)),
    scene(ACT, "Mining laser: hold R2", Kind::Action(Action::Mining)),
    scene(ACT, "Salvage beam: hold R2", Kind::Action(Action::Salvage)),
    scene(ACT, "Refuel", Kind::Action(Action::Refuel)),
    scene(ACT, "Zero-G: push a stick", Kind::Action(Action::ZeroG)),
];

/// Which scene is on, moved by the D-pad: left and right one scene, up and down one group.
#[derive(Default)]
pub struct Walk {
    pub at: usize,
    since: f64,
    was: Buttons,
}

impl Walk {
    pub fn step(&mut self, t: f64, now: Buttons) -> (&'static Scene, f64) {
        let pressed = now & !self.was;
        self.was = now;
        let n = SCENES.len();
        let group = SCENES[self.at].group;
        let first = |i: usize| SCENES.iter().position(|s| s.group == SCENES[i].group).unwrap_or(0);
        let to = if pressed & buttons::bit("right") != 0 {
            Some((self.at + 1) % n)
        } else if pressed & buttons::bit("left") != 0 {
            Some((self.at + n - 1) % n)
        } else if pressed & buttons::bit("down") != 0 {
            Some((0..n).map(|k| (self.at + k) % n).find(|i| SCENES[*i].group != group).unwrap_or(0))
        } else if pressed & buttons::bit("up") != 0 {
            Some(first((first(self.at) + n - 1) % n))
        } else {
            None
        };
        if let Some(to) = to {
            (self.at, self.since) = (to, t);
        }
        (&SCENES[self.at], t - self.since)
    }

    /// Where this scene is among its group: "Ships 2/13".
    pub fn place(&self) -> String {
        let group = SCENES[self.at].group;
        let of = SCENES.iter().filter(|s| s.group == group).count();
        let k = SCENES[..=self.at].iter().filter(|s| s.group == group).count();
        format!("{group} {k}/{of}")
    }
}

/// The engines of a maker's ship over ten seconds: they start, idle, push hard, cruise and stop.
pub fn engine(maker: &str, t: f64) -> (Snapshot, Held) {
    use crate::ship::Category::*;
    let class = crate::tables::SHIPS.iter().find(|(c, k)| crate::hum::maker(c) == maker && !matches!(k, Rover | Armour | Exosuit)).or_else(|| crate::tables::SHIPS.iter().find(|(c, _)| crate::hum::maker(c) == maker)).map_or("", |s| s.0);
    let boosting = (4.0..7.0).contains(&t);
    let ship = Ship {
        name: class.into(),
        class: class.into(),
        engines_off: t < 0.3 || t > 9.0,
        speed: ((t - 4.0) * 60.0).clamp(0.0, 180.0) as f32,
        boosting,
        boost: if boosting { 1.0 } else { 0.0 },
        g: 1.0,
        ..Ship::default()
    };
    (Snapshot { in_game: true, health: Some(1.0), heart: 70.0, place: Place::Seat, role: Role::Pilot as i32, mode: Mode::Flight as i32, ship: Some(ship), ..Snapshot::default() }, Held::empty())
}

/// The game's state and the held item, `t` seconds into a scene.
pub fn at(scene: &Scene, t: f64) -> (Snapshot, Held) {
    let p = t % ROUND;
    let mut s = Snapshot { in_game: true, health: Some(1.0), heart: 70.0, ..Snapshot::default() };
    let mut held = Held::empty();
    if let Kind::Item(class) = scene.kind {
        held = Held { kind: classify(class, None), class: class.into(), ..Held::empty() };
        return (s, held);
    }
    s.place = Place::Seat;
    s.role = Role::Pilot as i32;
    s.mode = Mode::Flight as i32;
    let mut ship = Ship {
        name: scene.name.into(),
        class: "AEGS_Gladius".into(),
        guns: true,
        shields: Some(1.0),
        health: Some(1.0),
        speed: 200.0,
        g: 1.0,
        quantum: Quantum::Idle as i32,
        master: 2,
        ..Ship::default()
    };
    match scene.kind {
        Kind::Item(_) => {}
        // Cruising, then a boost, then the gear and a touchdown.
        Kind::Ship(class) => {
            ship.class = class.into();
            ship.ground = matches!(class, "TMBL_Cyclone" | "TMBL_Nova" | "XIAN_Nox");
            if (2.0..4.0).contains(&p) {
                (ship.boosting, ship.boost, ship.boost_left) = (true, 1.0, Some(0.8));
            }
            if !ship.ground {
                let gear = if p < 4.5 { Gear::Retracted } else if p < 5.5 { Gear::Deploying } else { Gear::Deployed };
                ship.gear = Some(gear as i32);
                ship.fall = 3.0;
                ship.landed = p >= 6.5;
                if ship.landed {
                    ship.speed = 0.0;
                }
            }
        }
        Kind::Gun(name) => {
            s.mode = Mode::Combat as i32;
            ship.weapons = vec![Weapon { name: name.into(), powered: true, selected: true }];
        }
        Kind::Action(action) => {
            let second = (1.0..5.0).contains(&p);
            match action {
                Action::Power => ship.engines_off = second,
                Action::Master => {
                    ship.master = if second { 1 } else { 2 };
                    ship.spooling = (1.0..2.5).contains(&p) || (5.0..6.5).contains(&p);
                }
                Action::Scan => s.mode = Mode::Scanning as i32,
                Action::Countermeasures => {
                    let used = |from: f64| if p >= from { 1 } else { 0 };
                    ship.decoys = Some(10 - used(1.0) - used(2.0));
                    ship.noise = Some(10 - used(4.0) - used(5.5));
                }
                Action::ShieldSides => {
                    let hit = |from: f64| if p >= from { 0.7 } else { 1.0 };
                    ship.faces = vec![1.0, hit(5.0), hit(1.0), hit(3.0)];
                    ship.shields = Some(ship.faces.iter().sum::<f32>() / 4.0);
                }
                Action::Hurt => {
                    s.place = Place::Foot;
                    (s.health, s.heart) = (Some(0.25), 110.0);
                    return (s, held);
                }
                Action::Sprint => {
                    (s.place, s.heart) = (Place::Foot, 105.0 + 6.0 * p as f32);
                    return (s, held);
                }
                Action::Breath => {
                    (s.place, s.oxygen, s.breathable) = (Place::Foot, Some(0.4 - 0.04 * p as f32), Some(false));
                    return (s, held);
                }
                // From 70 metres down to where it stands.
                Action::Landing => {
                    let height = (70.0 - 10.0 * p as f32).max(0.0);
                    (ship.gear, ship.landed, ship.speed) = (Some(Gear::Deployed as i32), height <= 0.0, 10.0);
                    // The radar reads nearly nothing as the feet touch, and more once she stands.
                    (ship.height, ship.fall) = (Some(if height > 0.0 { 0.3 + height } else { 3.6 }), if height > 0.0 { 10.0 } else { 0.0 });
                }
                // Down at 40 metres a second from 300, out of it before the ground.
                Action::PullUp => {
                    let p = p as f32;
                    let (height, fall) = if p < 5.0 { (300.0 - 40.0 * p, 40.0) } else { (100.0, 0.0) };
                    (ship.gear, ship.landed, ship.speed) = (Some(Gear::Retracted as i32), false, 120.0);
                    (ship.height, ship.fall) = (Some(height), fall);
                }
                Action::Missile => ship.missile = (1.0..7.0).contains(&p),
                Action::Quantum => {
                    s.mode = Mode::QuantumNavigation as i32;
                    ship.master = 1;
                    ship.spool = ((p / 3.0) as f32).min(1.0);
                    ship.calibration = ((p / 2.0) as f32).min(1.0);
                    // Lined up on a target from the start, and half a second ready before it goes.
                    ship.quantum = if p < 3.5 {
                        Quantum::Aligning
                    } else if p < 6.0 {
                        Quantum::Traveling
                    } else if p < 7.0 {
                        Quantum::Cooldown
                    } else {
                        Quantum::Idle
                    } as i32;
                }
                Action::Mining => (s.mode, ship.class) = (Mode::Mining as i32, "MISC_Prospector".into()),
                Action::Salvage => (s.mode, ship.class) = (Mode::Salvage as i32, "DRAK_Vulture".into()),
                Action::Refuel => {
                    s.mode = Mode::Refuel as i32;
                    ship.hydrogen = Some((0.4 + p as f32 * 0.1).min(1.0));
                }
                Action::ZeroG => {
                    s.place = Place::Eva;
                    return (s, held);
                }
            }
        }
    }
    s.ship = Some(ship);
    (s, held)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::item::Kind as Item;

    #[test]
    fn every_scene_is_felt() {
        for scene in SCENES {
            let mut e = Engine::default();
            e.buttons = buttons::bit("ls-up");
            let mut felt = false;
            for i in 0..(2.0 * ROUND * 100.0) as u32 {
                let t = f64::from(i) * 0.01;
                let (s, held) = at(scene, t);
                assert!(!matches!(scene.kind, Kind::Item(_)) || held.kind != Item::Other, "{}", scene.name);
                // Pulls for a while, lets go, pulls again.
                let pull = if t % 6.0 > 0.5 && t % 6.0 < 5.0 { 255 } else { 0 };
                let out = e.step(t, Some(&s), &held, [pull, pull]).out;
                felt |= out.motors != [0, 0];
            }
            assert!(felt, "{} has no rumble", scene.name);
        }
    }

    #[test]
    fn the_d_pad_walks_scenes_and_groups() {
        let mut w = Walk::default();
        let press = |w: &mut Walk, b: &str| {
            w.step(0.0, buttons::bit(b));
            w.step(0.0, 0);
            w.place()
        };
        assert_eq!(press(&mut w, "right"), "Ships 2/13");
        assert_eq!(press(&mut w, "down"), "Ship guns 1/17");
        assert_eq!(press(&mut w, "down"), "Hand guns 1/15");
        assert_eq!(press(&mut w, "up"), "Ship guns 1/17");
        assert_eq!(press(&mut w, "up"), "Ships 1/13");
        assert_eq!(press(&mut w, "left"), "Actions 16/16");
    }
}
