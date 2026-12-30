//! Scenes played through the engine at 100 steps a second.
use sc_edge::engine::{Engine, Output};
use sc_edge::feel::Effect;
use sc_edge::gamelog::Held;
use sc_edge::item::Kind;
use sc_edge::layer::Layer;
use sc_edge::snapshot::*;

struct Play { engine: Engine, t: f64, s: Snapshot, held: Held, pull: [u8; 2], layer: Layer, emptied: u32 }

impl Play {
    fn new() -> Self {
        let s = Snapshot { in_game: true, health: Some(1.0), heart: 70.0, ..Default::default() };
        let mut p = Play { engine: Engine::default(), t: 0.0, s, held: Held::empty(), pull: [0; 2], layer: Layer::NotInGame, emptied: 0 };
        p.run(0.5);
        p
    }
    fn hold(&mut self, kind: Kind) { self.held = Held { kind, class: "x".into(), ..Held::empty() }; }
    fn run(&mut self, secs: f64) -> Vec<Output> {
        (0..(secs * 100.0).round() as u32).map(|_| {
            self.t += 0.01;
            let step = self.engine.step(self.t, Some(&self.s), &self.held, self.pull);
            self.layer = step.layer;
            self.emptied += u32::from(step.hands_emptied);
            step.out
        }).collect()
    }
    fn fly(&mut self, mode: Mode) {
        self.s.place = Place::Seat;
        self.s.role = Role::Pilot as i32;
        self.s.mode = mode as i32;
        self.s.ship = Some(Ship { name: "Test".into(), shields: Some(1.0), health: Some(1.0), guns: true, g: 1.0, ..Default::default() });
    }
}

/// How often the motors start; before the first step they are taken to be still.
fn starts(out: &[Output]) -> usize {
    let on = |o: &Output| o.motors != [0, 0];
    usize::from(on(&out[0])) + out.windows(2).filter(|w| !on(&w[0]) && on(&w[1])).count()
}
fn peak(out: &[Output]) -> u8 { out.iter().map(|o| o.motors[0].max(o.motors[1])).max().unwrap() }

#[test]
fn each_item_has_its_own_trigger() {
    let mut p = Play::new();
    let mut seen = Vec::new();
    use Kind::*;
    for kind in [Pistol, Smg, Rifle, Lmg, Shotgun, Sniper, Launcher, Medical, Salvage, Mining, Cutter, Extinguisher] {
        p.hold(kind);
        p.pull = [0; 2];
        let rest = p.run(0.5).last().unwrap().r2;
        assert_eq!(p.run(0.5).iter().map(|o| o.motors).max(), Some([0, 0]), "{kind:?} shakes untouched");
        p.pull = [0, 255];
        let out = p.run(1.0);
        assert!(peak(&out) > 0, "{kind:?} is not felt");
        let both = (rest, out.last().unwrap().r2);
        assert!(!seen.contains(&both), "{kind:?} feels like another");
        seen.push(both);
    }
    for kind in [Empty, Tool, Melee, Other] {
        p.hold(kind);
        p.pull = [0, 255];
        p.run(0.5);
        let out = p.run(0.5);
        assert!(out.iter().all(|o| o.r2 == Effect::Off && o.motors == [0, 0]), "{kind:?}");
    }
}

#[test]
fn a_sniper_kicks_once_and_a_rifle_goes_on() {
    let mut p = Play::new();
    p.hold(Kind::Sniper);
    p.pull = [0, 255];
    assert_eq!(starts(&p.run(2.0)), 1);
    p.pull = [0, 0];
    p.run(0.2);
    p.pull = [0, 255];
    assert_eq!(starts(&p.run(1.0)), 1, "again on the next pull");
    p.hold(Kind::Rifle);
    p.pull = [0, 0];
    p.run(0.5);
    p.pull = [0, 255];
    let shots = starts(&p.run(2.0));
    assert!((20..=23).contains(&shots), "{shots} shots in 2 s at 11 a second");
}

#[test]
fn weapons_are_loose_in_an_armistice_zone_but_the_medical_gun_is_not() {
    let mut p = Play::new();
    p.s.armistice = true;
    p.hold(Kind::Rifle);
    assert_eq!(p.run(0.3).last().unwrap().r2, Effect::Off);
    p.hold(Kind::Medical);
    assert_ne!(p.run(0.3).last().unwrap().r2, Effect::Off);
}

#[test]
fn layers_follow_the_game() {
    let mut p = Play::new();
    for (kind, layer) in [(Kind::Empty, Layer::Foot), (Kind::Rifle, Layer::FootGun), (Kind::Medical, Layer::FootMedical), (Kind::Tractor, Layer::FootTractor), (Kind::Cutter, Layer::FootTool)] {
        p.hold(kind);
        p.run(0.02);
        assert_eq!(p.layer, layer, "at once with the item");
    }
    p.s.place = Place::Seat;
    p.run(0.5);
    assert_eq!((p.layer, p.emptied), (Layer::Passenger, 1), "before the ship's data come");
    for (mode, layer) in [(Mode::Flight, Layer::Flying), (Mode::Combat, Layer::Combat), (Mode::Missile, Layer::Missile), (Mode::Scanning, Layer::Scanning), (Mode::Mining, Layer::Mining), (Mode::Salvage, Layer::Salvage), (Mode::Refuel, Layer::Refuel), (Mode::QuantumNavigation, Layer::Quantum), (Mode::Turret, Layer::Turret)] {
        p.fly(mode);
        p.run(0.5);
        assert_eq!(p.layer, layer);
    }
    p.fly(Mode::Combat);
    p.s.ship.as_mut().unwrap().landed = true;
    p.run(0.5);
    assert_eq!(p.layer, Layer::Landed);
    p.s.ship.as_mut().unwrap().ground = true;
    p.run(0.5);
    assert_eq!(p.layer, Layer::Driving);
    p.s.menu = true;
    p.run(0.5);
    assert_eq!(p.layer, Layer::Menu);
    p.s.menu = false;
    p.s.health = Some(0.0);
    p.run(0.5);
    assert_eq!((p.layer, p.emptied), (Layer::Down, 1), "sitting all along");
}

#[test]
fn a_menu_does_not_empty_the_hand() {
    let mut p = Play::new();
    p.hold(Kind::Rifle);
    p.run(0.5);
    p.s.menu = true;
    let out = p.run(0.5);
    assert_eq!((p.layer, out.last().unwrap().r2), (Layer::Menu, Effect::Off));
    p.s.menu = false;
    p.run(0.5);
    assert_eq!((p.layer, p.emptied), (Layer::FootGun, 0));
}

#[test]
fn a_ships_door_does_not_make_the_layer_flicker() {
    let mut p = Play::new();
    for i in 0..60 {
        p.s.place = if i % 2 == 0 { Place::Eva } else { Place::Foot };
        p.run(0.05);
        assert_eq!(p.layer, Layer::Foot);
    }
    p.s.place = Place::Eva;
    p.run(1.7);
    assert_eq!(p.layer, Layer::Eva);
}

#[test]
fn a_ship_is_felt() {
    let mut p = Play::new();
    p.fly(Mode::Combat);
    p.run(1.0);
    assert_eq!(peak(&p.run(1.0)), 0, "calm flight is silent");
    let ship = |p: &mut Play, f: &dyn Fn(&mut Ship)| { f(p.s.ship.as_mut().unwrap()); peak(&p.run(0.1)) };
    let small = ship(&mut p, &|s| s.shields = Some(0.95));
    p.run(1.0);
    let big = ship(&mut p, &|s| s.shields = Some(0.45));
    assert!(small > 0 && big > small, "{small} {big}");
    p.run(1.0);
    assert_eq!(ship(&mut p, &|s| s.shields = Some(1.0)), 0, "shields that recover are no hit");
    assert!(ship(&mut p, &|s| s.health = Some(0.9)) > 100);
    p.run(1.0);
    // Another ship with less shield is no hit.
    assert_eq!(ship(&mut p, &|s| { s.name = "Other".into(); s.shields = Some(0.2) }), 0);
    assert!(ship(&mut p, &|s| s.quantum = Quantum::Traveling as i32) > 200);
    // Low boost pulses in L2.
    p.fly(Mode::Flight);
    let s = p.s.ship.as_mut().unwrap();
    (s.boosting, s.boost, s.boost_left) = (true, 1.0, Some(0.1));
    assert!(matches!(p.run(0.5).last().unwrap().l2, Effect::Shake { .. }));
    // Guns without power: loose.
    p.fly(Mode::Combat);
    p.s.ship.as_mut().unwrap().guns = false;
    assert_eq!(p.run(0.5).last().unwrap().r2, Effect::Off);
}

#[test]
fn lights_and_a_game_that_is_gone() {
    let mut p = Play::new();
    assert_eq!(p.run(0.1).last().unwrap().light, Some([0, 200, 60]));
    p.fly(Mode::Flight);
    assert_eq!(p.run(0.5).last().unwrap().light, Some([0, 80, 255]));
    p.s.ship.as_mut().unwrap().missile = true;
    let red = p.run(1.0).iter().filter(|o| o.light == Some([255, 0, 0])).count();
    assert!((40..=60).contains(&red), "flashes: {red}");
    p.pull = [0, 255];
    let step = p.engine.step(p.t, None, &p.held, p.pull);
    assert_eq!(step.out, Output::default());
    p.engine.strengths.light = 0.0;
    p.engine.strengths.triggers = 0.0;
    p.engine.strengths.rumble = 0.0;
    p.hold(Kind::Sniper);
    p.s.place = Place::Foot;
    p.pull = [255, 255];
    assert!(p.run(1.0).iter().all(|o| *o == Output::default()), "all off means off");
}

#[test]
fn a_low_health_has_a_heartbeat() {
    let mut p = Play::new();
    p.s.health = Some(0.3);
    p.s.heart = 120.0;
    p.run(1.0);
    let beats = starts(&p.run(5.0));
    assert!((18..=21).contains(&beats), "two pushes a beat, two beats a second: {beats}");
}

#[test]
fn a_grenade_only_clicks() {
    let mut p = Play::new();
    p.hold(Kind::Grenade);
    assert!(matches!(p.run(0.5).last().unwrap().r2, Effect::Break { .. }));
    p.pull = [0, 255];
    let out = p.run(1.0);
    assert_eq!(starts(&out), 1);
    assert!(out.iter().filter(|o| o.motors != [0, 0]).count() <= 4);
}

/// Hundredths of a second at which the motors start.
fn onsets(out: &[Output]) -> Vec<usize> {
    (0..out.len()).filter(|&i| out[i].motors != [0, 0] && (i == 0 || out[i - 1].motors == [0, 0])).collect()
}

#[test]
fn a_med_pen_follows_the_injection_and_pulls_like_no_gun() {
    let mut p = Play::new();
    p.hold(Kind::Injector);
    let out = p.run(0.5);
    assert!(matches!(out.last().unwrap().r2, Effect::Resist { .. }), "no gun's break");
    p.pull = [0, 255];
    let out = p.run(2.5);
    assert!(out.iter().all(|o| matches!(o.r2, Effect::Resist { .. })));
    let at = onsets(&out);
    assert!(at.len() >= 4 && (40..=50).contains(&at[0]), "press, shot, dose, away: {at:?}");
    assert_eq!(peak(&out[200..]), 0, "over after two seconds");
    // Into another: the press and the shot only.
    p.pull = [0, 0];
    p.run(0.2);
    p.pull = [255, 0];
    assert_eq!(onsets(&p.run(2.5)).len(), 2);
}

#[test]
fn cross_uses_a_med_pen_even_before_it_is_in_the_hand() {
    let mut p = Play::new();
    p.hold(Kind::Rifle);
    p.run(0.5);
    p.engine.buttons = sc_edge::buttons::bit("cross");
    assert_eq!(peak(&p.run(0.3)), 0, "with a rifle Cross is nothing of the pen's");
    p.engine.buttons = 0;
    p.hold(Kind::Injector);
    let out = p.run(2.5);
    assert!(onsets(&out).len() >= 4, "{:?}", onsets(&out));
    // Only drawn, long after Cross: nothing is injected.
    p.hold(Kind::Empty);
    p.run(3.0);
    p.hold(Kind::Injector);
    assert_eq!(peak(&p.run(2.0)), 0);
}

#[test]
fn the_left_trigger_hums_where_it_aims_and_brakes_in_a_car() {
    let mut p = Play::new();
    let hum = sc_edge::feel::AIM;
    p.pull = [255, 0];
    for kind in [Kind::Pistol, Kind::Sniper, Kind::Lmg] {
        p.hold(kind);
        let out = p.run(1.0);
        assert!(out.iter().all(|o| o.l2 == hum), "{kind:?}");
    }
    p.hold(Kind::Empty);
    for mode in [Mode::Flight, Mode::Combat, Mode::Turret, Mode::Missile, Mode::Scanning] {
        p.fly(mode);
        p.s.ship.as_mut().unwrap().class = "AEGS_Gladius".into();
        p.run(1.0);
        let out = p.run(1.0);
        assert!(out.iter().all(|o| o.l2 == hum), "{mode:?}");
    }
    let car = p.s.ship.as_mut().unwrap();
    (car.class, car.ground) = ("TMBL_Cyclone".into(), true);
    p.s.mode = Mode::Flight as i32;
    assert!(matches!(p.run(0.5).last().unwrap().l2, Effect::Resist { .. }), "the brake");
}

#[test]
fn a_burst_stops_by_itself_and_the_second_mode_feels_otherwise() {
    let mut held = Held { kind: Kind::Pistol, class: "klwe_pistol_energy_01".into(), ..Held::empty() };
    let kicks = |held: &Held| {
        let mut engine = Engine::default();
        let snapshot = Snapshot { in_game: true, place: Place::Foot, health: Some(1.0), ..Snapshot::default() };
        let (mut kicks, mut on) = (0, false);
        for i in 0..600 {
            let out = engine.step(f64::from(i) * 0.004, Some(&snapshot), held, [0, if i < 200 { 0 } else { 255 }]).out;
            let now = out.motors[1] > 0;
            kicks += u32::from(now && !on);
            on = now;
        }
        kicks
    };
    assert_eq!(kicks(&held), 3);
    held.mode = 1;
    assert_eq!(kicks(&held), 1);
}
