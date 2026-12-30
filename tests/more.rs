use sc_edge::dbox::{Beam, Cue};
use sc_edge::engine::{Engine, Step};
use sc_edge::feel::Effect;
use sc_edge::gamelog::Held;
use sc_edge::item::Kind;
use sc_edge::snapshot::{Mode, Place, Quantum, Role, Ship, Snapshot, Weapon};

fn foot(health: f32) -> Snapshot {
    Snapshot { in_game: true, health: Some(health), heart: 70.0, ..Snapshot::default() }
}

fn seated(ship: Ship) -> Snapshot {
    Snapshot { place: Place::Seat, role: Role::Pilot as i32, ship: Some(ship), ..foot(1.0) }
}

/// Runs a second of frames from `from` and gives the last step and the strongest rumble seen.
fn run(e: &mut Engine, from: f64, s: &Snapshot, held: &Held, pull: [u8; 2]) -> (Step, u8) {
    let mut most = 0;
    let mut last = e.step(from, Some(s), held, pull);
    for n in 1..100 {
        last = e.step(from + f64::from(n) * 0.01, Some(s), held, pull);
        most = most.max(last.out.motors[0].max(last.out.motors[1]));
    }
    (last, most)
}

#[test]
fn low_health_is_noted_until_clearly_back() {
    let (mut e, none) = (Engine::default(), Held::empty());
    let mut low = |t, h| {
        run(&mut e, t, &foot(h), &none, [0, 0]);
        e.low
    };
    assert_eq!([low(0.0, 0.9), low(2.0, 0.45), low(4.0, 0.51), low(6.0, 0.55), low(8.0, 0.51)], [false, true, true, false, false]);
}

#[test]
fn a_ground_pedal_kicks_down_past_the_wall() {
    let (mut e, none) = (Engine::default(), Held::empty());
    let car = seated(Ship { name: "Cyclone".into(), class: "TMBL_Cyclone".into(), ground: true, ..Ship::default() });
    let (step, _) = run(&mut e, 0.0, &car, &none, [0, 100]);
    assert!(matches!(step.out.r2, Effect::Break { from: 5, to: 7, .. }), "{:?}", step.out.r2);
    let (_, kick) = run(&mut e, 2.0, &car, &none, [0, 230]);
    assert!(kick > 100, "{kick}");
}

#[test]
fn a_cruise_and_a_long_jump_are_quiet() {
    let (mut e, none) = (Engine::default(), Held::empty());
    e.strengths.engine = 0.0;
    let ship = |quantum| seated(Ship { name: "Gladius".into(), class: "AEGS_Gladius".into(), quantum, master: 1, eta: Some(60.0), ..Ship::default() });
    let (_, idle) = run(&mut e, 0.0, &ship(Quantum::Idle as i32), &none, [0, 0]);
    let (_, start) = run(&mut e, 2.0, &ship(Quantum::Traveling as i32), &none, [0, 0]);
    let (_, later) = run(&mut e, 20.0, &ship(Quantum::Traveling as i32), &none, [0, 0]);
    assert!(idle == 0 && start > 100 && later == 0, "{idle} {start} {later}");
    let (_, arrived) = run(&mut e, 22.0, &ship(Quantum::Idle as i32), &none, [0, 0]);
    assert!(arrived > 60, "{arrived}");
}

fn tractor() -> Held {
    Held { kind: Kind::Tractor, class: "grin_tractor_01".into(), ..Held::empty() }
}

/// `secs` with the tractor in hand, both triggers at `pull`. With a `load` the feed says so with every frame, and
/// speaks of a beam and of shots in bursts besides, as recorded.
fn beam(e: &mut Engine, from: f64, secs: f64, pull: [u8; 2], load: bool) -> Vec<sc_edge::engine::Output> {
    let (s, held) = (foot(1.0), tractor());
    (0..(secs * 100.0).round() as usize)
        .map(|i| {
            if load {
                e.cues.push(Cue::Grip(true));
                match i % 26 {
                    0 => e.cues.push(Cue::Shot(0.4)),
                    1..6 => e.cues.push(Cue::Beam(Some((Beam::Tractor, 0.5)))),
                    6 => e.cues.push(Cue::Beam(None)),
                    _ => {}
                }
            }
            e.step(from + i as f64 / 100.0, Some(&s), &held, pull).out
        })
        .collect()
}

#[test]
fn the_tractor_is_limp_until_it_has_something_then_clicks_and_pulses() {
    use sc_edge::engine::Hold;
    let limp = |o: &sc_edge::engine::Output| (o.l2, o.r2, o.motors) == (Effect::Off, Effect::Off, [0; 2]);
    let mut e = Engine::default();
    e.live = true;
    // The beam at nothing, triggers pulled: free, and nothing hums.
    e.buttons = sc_edge::buttons::bit("r1");
    assert!(beam(&mut e, 0.0, 2.0, [200, 200], false).iter().skip(30).all(limp));
    // It takes hold: one click on both, with a bump.
    let on = beam(&mut e, 2.0, 5.0, [0, 0], true);
    assert!(on[..7].iter().all(|o| o.l2 == o.r2 && matches!(o.r2, Effect::Shake { force: 5.., .. })), "{:?}", on[0]);
    assert!(on[2].motors[0] > 120, "{:?}", on[2]);
    // Then the same soft purr on both that comes and goes, and a hum that swells with it and never stops. Nothing
    // of the bursts is felt, and there is no second click.
    let rest = &on[9..];
    assert!(rest.iter().all(|o| o.l2 == o.r2 && matches!(o.r2, Effect::Off | Effect::Shake { force: 1..=2, .. })));
    let starts = rest.windows(2).filter(|w| w[0].r2 == Effect::Off && w[1].r2 != Effect::Off).count();
    assert!((2..=4).contains(&starts), "{starts} pulses in five seconds");
    let hum = |f: fn(u8, u8) -> u8| rest.iter().map(|o| o.motors[0]).reduce(f).unwrap();
    let (low, high) = (hum(u8::min), hum(u8::max));
    assert!((15..30).contains(&low) && (50..80).contains(&high), "{low} to {high}");
    // Pulled, that trigger ticks, quicker when deeper; the other goes on with the pulse.
    let hz = |o: &[sc_edge::engine::Output]| if let Effect::Shake { hz, .. } = o.last().unwrap().r2 { hz } else { 0 };
    let (a_bit, deep) = (beam(&mut e, 7.0, 1.0, [0, 80], true), beam(&mut e, 8.0, 1.0, [0, 255], true));
    assert!(hz(&a_bit) > 0 && hz(&deep) > hz(&a_bit) && deep.iter().any(|o| o.l2 == Effect::Off));
    // Let go, though the button is still held: limp again at once.
    assert!(beam(&mut e, 9.0, 1.0, [0, 255], false)[30..].iter().all(limp));
    // The other ways: no shaking, or nothing but the click.
    e.hold = Hold::Swell;
    let swell = beam(&mut e, 10.0, 3.0, [0, 0], true);
    assert!(swell[9..].iter().all(|o| matches!(o.r2, Effect::Off | Effect::Resist { force: 1..=4, .. })) && swell[9..].iter().any(|o| o.r2 != Effect::Off));
    beam(&mut e, 13.0, 1.0, [0, 0], false);
    e.hold = Hold::Click;
    let click = beam(&mut e, 14.0, 3.0, [0, 0], true);
    assert!(click[0].r2 != Effect::Off && click[9..].iter().all(|o| o.r2 == Effect::Off && o.motors[0] > 0));
}

#[test]
fn without_the_feed_the_tractor_goes_by_its_buttons() {
    let mut e = Engine::default();
    assert!(beam(&mut e, 0.0, 1.0, [0, 0], false).iter().all(|o| o.r2 == Effect::Off));
    e.buttons = sc_edge::buttons::bit("l1");
    let out = beam(&mut e, 1.0, 1.0, [0, 0], false);
    assert!(out[1].r2 != Effect::Off && out[1].l2 == out[1].r2 && out.last().unwrap().motors[0] > 15);
    e.strengths.tractor = 0.0;
    assert!(beam(&mut e, 2.0, 1.0, [0, 255], false).iter().all(|o| (o.r2, o.motors) == (Effect::Off, [0; 2])));
}

#[test]
fn a_tools_beam_does_not_stutter() {
    // The cutter's hum goes on however the reading swings, and stops with the flag.
    let mut e = Engine::default();
    e.live = true;
    let (s, held) = (foot(1.0), Held { kind: Kind::Cutter, class: "grin_multitool_01".into(), ..Held::empty() });
    let mut quiet = Vec::new();
    for i in 0..400 {
        if i < 300 {
            e.cues.push(Cue::Grip(true));
            e.cues.push(if i % 26 < 6 { Cue::Beam(Some((Beam::Weapon, 0.6))) } else { Cue::Beam(None) });
        }
        let o = e.step(i as f64 / 100.0, Some(&s), &held, [0, 255]).out;
        if o.motors == [0; 2] {
            quiet.push(i);
        }
    }
    // The first moments pass before the engine takes you to be on foot.
    assert!(quiet.iter().all(|i| *i < 20 || *i > 310) && quiet.contains(&350), "{quiet:?}");
}

#[test]
fn an_empty_gun_is_quiet_while_the_feed_is_live() {
    let gun = Held { kind: Kind::Rifle, class: "behr_rifle_ballistic_01".into(), ..Held::empty() };
    let most = |live| {
        let mut e = Engine::default();
        e.live = live;
        run(&mut e, 0.0, &foot(1.0), &gun, [0, 0]);
        run(&mut e, 2.0, &foot(1.0), &gun, [0, 255])
    };
    let (step, rumble) = most(true);
    assert!(rumble == 0 && !matches!(step.out.r2, Effect::Shake { .. }), "{rumble} {:?}", step.out.r2);
    assert!(most(false).1 > 0, "without the feed the shots are guessed");
}

#[test]
fn out_of_rounds_the_trigger_goes_limp_until_a_reload() {
    let mut gun = Held { kind: Kind::Rifle, class: "behr_rifle_ballistic_01".into(), ..Held::empty() };
    let mut e = Engine::default();
    e.live = true;
    let s = foot(1.0);
    run(&mut e, 0.0, &s, &gun, [0, 0]);
    // It fires once, then the shots stop under the held trigger.
    e.cues.push(Cue::Shot(1.0));
    let (step, _) = run(&mut e, 2.0, &s, &gun, [0, 255]);
    assert_eq!(step.out.r2, Effect::Off);
    run(&mut e, 4.0, &s, &gun, [0, 0]);
    let (step, click) = run(&mut e, 6.0, &s, &gun, [0, 255]);
    assert!(step.out.r2 == Effect::Off && click > 0, "{:?} {click}", step.out.r2);
    gun.reloads += 1;
    let (step, _) = run(&mut e, 8.0, &s, &gun, [0, 0]);
    assert_ne!(step.out.r2, Effect::Off);
}

#[test]
fn a_ground_vehicle_known_only_by_its_seat_still_has_pedals() {
    let (mut e, none) = (Engine::default(), Held::empty());
    let ursa = Snapshot { place: Place::Seat, role: Role::Pilot as i32, seat: "RSI_Ursa_Rover_SCItem_Seat_Pilot_1".into(), ..foot(1.0) };
    let (step, rumble) = run(&mut e, 0.0, &ursa, &none, [0, 100]);
    assert!(matches!(step.out.r2, Effect::Break { from: 5, to: 7, .. }), "{:?}", step.out.r2);
    assert!(rumble > 0);
    let (_, kick) = run(&mut e, 2.0, &ursa, &none, [0, 230]);
    assert!(kick > 100, "{kick}");
    // A spell of "menu" while the HUD still shows the vehicle.
    e.driving = true;
    let menu = Snapshot { menu: true, ..ursa.clone() };
    let (step, _) = run(&mut e, 4.0, &menu, &none, [0, 100]);
    assert!(matches!(step.out.r2, Effect::Break { .. }), "{:?}", step.out.r2);
}

#[test]
fn a_ground_engine_is_felt_by_its_revs() {
    let (mut e, none) = (Engine::default(), Held::empty());
    let ursa = Snapshot { place: Place::Seat, role: Role::Pilot as i32, seat: "RSI_Ursa_Rover_SCItem_Seat_Pilot_1".into(), ..foot(1.0) };
    e.strengths.engine = 0.0;
    let mut at = |from: f64, rpm: f32, speed: f32| {
        let mut most = 0;
        for n in 0..50 {
            let t = from + f64::from(n) * 0.01;
            e.cues.push(Cue::Ground { rpm, speed });
            most = most.max(e.step(t, Some(&ursa), &none, [0, 0]).out.motors[0]);
        }
        most
    };
    let (parked, slow, fast) = (at(1.0, 850.0, 0.0), at(2.0, 1500.0, 5.0), at(3.0, 7500.0, 30.0));
    assert!(parked == 0 && slow > 0 && fast > slow, "{parked} {slow} {fast}");
}

/// At the guns, R2 held for half of every second; your shots come while it is held.
fn fire(e: &mut Engine, from: f64, s: &Snapshot, secs: f64) -> Vec<Step> {
    let none = Held::empty();
    (0..(secs * 100.0) as usize)
        .map(|n| {
            let pulled = n % 100 >= 50;
            if pulled && n % 10 == 0 {
                e.cues.push(Cue::ShipShot(0.75));
            }
            e.step(from + n as f64 * 0.01, Some(s), &none, [0, if pulled { 255 } else { 0 }])
        })
        .collect()
}

/// After its window was away the game went on saying something the guns proved wrong, until the seat was
/// taken anew: R2 stayed loose while it fired.
#[test]
fn your_own_shots_say_more_than_the_games_word_for_the_guns() {
    let gun = Weapon { name: "M7A Laser Cannon".into(), powered: true, selected: true };
    let good = Snapshot { mode: Mode::Combat as i32, ..seated(Ship { name: "M80".into(), class: "ORIG_m80".into(), guns: true, master: 2, weapons: vec![gun], ..Ship::default() }) };
    let feels = |s: &Snapshot| {
        let mut e = Engine::default();
        fire(&mut e, 0.0, &good, 3.0);
        let out = fire(&mut e, 3.0, s, 4.0);
        (out[330].out.r2, out[395].out.r2)
    };
    let (rest, pulled) = feels(&good);
    assert!(rest != Effect::Off && pulled != Effect::Off);
    type Change = fn(&mut Snapshot);
    let stale: [(&str, Change); 5] = [
        ("no gun is ready", |s| s.ship.as_mut().unwrap().dry = true),
        ("the guns have no power", |s| s.ship.as_mut().unwrap().guns = false),
        ("a menu is open", |s| s.menu = true),
        ("no mode at all", |s| s.mode = Mode::Unspecified as i32),
        ("an armistice", |s| s.armistice = true),
    ];
    for (word, change) in stale {
        let mut s = good.clone();
        change(&mut s);
        assert_eq!(feels(&s), (rest, pulled), "{word}");
    }
    // The ship's data gone altogether: a gun's trigger still, if not that gun's.
    let feel = feels(&Snapshot { ship: None, seat: "Seat_Pilot".into(), ..good.clone() });
    assert!(feel.0 != Effect::Off, "{feel:?}");
}

#[test]
fn guns_that_really_do_not_fire_stay_loose() {
    let mut s = seated(Ship { name: "M80".into(), class: "ORIG_m80".into(), guns: true, master: 2, ..Ship::default() });
    s.mode = Mode::Combat as i32;
    let (mut e, none) = (Engine::default(), Held::empty());
    fire(&mut e, 0.0, &s, 3.0);
    // The last round and the news that it was the last cross each other.
    s.ship.as_mut().unwrap().dry = true;
    e.cues.push(Cue::ShipShot(0.75));
    assert_eq!(run(&mut e, 3.0, &s, &none, [0, 255]).0.out.r2, Effect::Off);
    // A gunner of yours fires while your finger is off R2.
    for n in 0..200 {
        if n % 10 == 0 {
            e.cues.push(Cue::ShipShot(0.75));
        }
        assert_eq!(e.step(5.0 + f64::from(n) * 0.01, Some(&s), &none, [0, 0]).out.r2, Effect::Off);
    }
    // And a car keeps its pedals, whatever is fired from it.
    let car = seated(Ship { name: "Cyclone".into(), class: "TMBL_Cyclone".into(), ground: true, guns: true, ..Ship::default() });
    let mut e = Engine::default();
    let last = fire(&mut e, 0.0, &car, 4.0).pop().unwrap();
    assert_eq!(last.layer, sc_edge::layer::Layer::Driving);
}

/// The scenes of the feel test run through, and the jump shows the moment the drive waits for you.
#[test]
fn every_scene_of_the_feel_test_plays() {
    use sc_edge::demo::{at, SCENES};
    for scene in SCENES {
        let mut e = Engine::default();
        let mut felt = false;
        for n in 0..1000 {
            let t = f64::from(n) * 0.01;
            let (s, held) = at(scene, t);
            e.buttons = if n % 200 < 100 { sc_edge::buttons::bit("ls-up") } else { 0 };
            let out = e.step(t, Some(&s), &held, [0, if n % 200 < 100 { 255 } else { 0 }]).out;
            felt |= out.motors != [0, 0] || out.r2 != Effect::Off || out.l2 != Effect::Off;
        }
        assert!(felt, "nothing to feel in {}", scene.name);
    }
    let jump = SCENES.iter().find(|s| s.name == "Quantum jump").unwrap();
    let ready = (0..100).filter(|n| at(jump, f64::from(*n) * 0.1).0.ship.unwrap().quantum_ready()).count();
    assert!(ready >= 3, "{ready} tenths of a second");
}

/// The feed told one shot and then fell silent: the app's own kick must come back.
#[test]
fn a_silent_feed_gives_the_shots_back() {
    let ship = Snapshot { in_game: true, place: Place::Seat, role: sc_edge::snapshot::Role::Pilot as i32, seat: "X_Seat_Pilot".into(), mode: Mode::Combat as i32, health: Some(1.0),
        ship: Some(Ship { name: "a".into(), class: "AEGS_Gladius".into(), guns: true, weapons: vec![sc_edge::snapshot::Weapon { name: "Y Ballistic Cannon".into(), powered: true, selected: true }], ..Ship::default() }), ..Snapshot::default() };
    let strongest = |e: &mut Engine, from: f64| {
        (0..400).map(|n| {
            let pull = if (n / 100) % 2 == 1 { [0, 255] } else { [0, 0] };
            let s = e.step(from + f64::from(n) * 0.01, Some(&ship), &Held::empty(), pull);
            if pull[1] > 0 { s.out.motors[0].max(s.out.motors[1]) } else { 0 }
        }).max().unwrap()
    };
    let mut e = Engine::default();
    e.strengths.engine = 0.0;
    let before = strongest(&mut e, 1.0);
    e.live = true;
    e.cues.push(Cue::ShipShot(0.75));
    e.step(6.0, Some(&ship), &Held::empty(), [0, 0]);
    assert_eq!(strongest(&mut e, 7.0), 0, "with the feed on, a pull without a shot is dead");
    e.live = false;
    assert_eq!(strongest(&mut e, 20.0), before);
    assert!(before > 100);
}

#[test]
fn the_small_lights_are_a_gauge() {
    let lamps = |s: &Snapshot| {
        let mut e = Engine::default();
        e.gauge = true;
        e.step(1.0, Some(s), &Held::empty(), [0, 0]).out.lamps
    };
    let with = |shields, health, class: &str| seated(Ship { shields, health, class: class.into(), ..Ship::default() });
    assert_eq!(lamps(&foot(1.0)), Some(5));
    assert_eq!(lamps(&foot(0.98)), Some(4), "a scratch is seen");
    assert_eq!(lamps(&foot(0.05)), Some(1));
    assert_eq!(lamps(&with(Some(0.5), Some(1.0), "AEGS_Gladius")), Some(2));
    assert_eq!(lamps(&with(Some(0.0), Some(1.0), "AEGS_Gladius")), Some(0));
    assert_eq!(lamps(&with(Some(0.0), Some(0.7), "XIAN_Nox")), Some(3), "no shields: its health");
    assert_eq!(lamps(&with(None, None, "AEGS_Gladius")), None);
    let mut e = Engine::default();
    let mut now = |on: bool, t: f64| {
        e.gauge = on;
        e.step(t, Some(&foot(1.0)), &Held::empty(), [0, 0]).out.lamps
    };
    assert_eq!(now(false, 1.0), None, "never on: left alone");
    assert_eq!(now(true, 2.0), Some(5));
    assert_eq!(now(false, 3.0), Some(0), "switched off, they go out");
}

#[test]
fn the_ground_ticks_quicker_and_hovering_is_silent() {
    let (mut e, none) = (Engine::default(), Held::empty());
    e.strengths.engine = 0.0;
    let ship = |height: f32, fall: f32| seated(Ship { name: "Gladius".into(), class: "AEGS_Gladius".into(), master: 2, gear: Some(sc_edge::snapshot::Gear::Deployed as i32), height: Some(height), fall, speed: 8.0, ..Ship::default() });
    // How often the light motor starts in three seconds.
    let mut count = |from: f64, s: &Snapshot| {
        let (mut n, mut was) = (0, 0);
        for k in 0..300 {
            let now = e.step(from + f64::from(k) * 0.01, Some(s), &none, [0, 0]).out.motors[1];
            n += u32::from(now > 40 && was <= 40);
            was = now;
        }
        n
    };
    let far = count(0.0, &ship(140.0, 4.0));
    let near = count(10.0, &ship(12.0, 3.0));
    assert!((2..=4).contains(&far) && near >= 10, "{far} {near}");
    assert_eq!(count(20.0, &ship(12.0, 0.0)), 0, "hovering");
    assert_eq!(count(30.0, &ship(400.0, 9.0)), 0, "high up");
    e.strengths.landing = 0.0;
    let mut most = 0;
    for k in 0..300 {
        most = most.max(e.step(40.0 + f64::from(k) * 0.01, Some(&ship(12.0, 3.0)), &none, [0, 0]).out.motors[1]);
    }
    assert_eq!(most, 0, "switched off");
}

#[test]
fn a_heart_is_felt_out_of_breath_and_a_breath_with_little_air() {
    let (mut e, none) = (Engine::default(), Held::empty());
    let at = |heart, oxygen| Snapshot { heart, oxygen: Some(oxygen), breathable: Some(false), ..foot(1.0) };
    let (_, rest) = run(&mut e, 0.0, &at(60.0, 1.0), &none, [0, 0]);
    let (_, walk) = run(&mut e, 2.0, &at(100.0, 1.0), &none, [0, 0]);
    let (_, sprint) = run(&mut e, 4.0, &at(145.0, 1.0), &none, [0, 0]);
    assert!(rest == 0 && walk == 0 && (30..90).contains(&sprint), "{rest} {walk} {sprint}");
    // Breaths swell and ebb: over a whole one the motors reach nothing and something.
    let level = |e: &mut Engine, from: f64, oxygen| {
        let all: Vec<u8> = (0..600).map(|n| { let m = e.step(from + f64::from(n) * 0.01, Some(&at(60.0, oxygen)), &none, [0, 0]).out.motors; m[0].max(m[1]) }).collect();
        (*all.iter().min().unwrap(), *all.iter().max().unwrap())
    };
    assert_eq!(level(&mut e, 10.0, 0.6), (0, 0));
    let (_, some) = level(&mut e, 20.0, 0.35);
    let (none_left, more) = level(&mut e, 30.0, 0.1);
    assert!(some > 20 && more > some && more < 110 && none_left == 0, "{some} {more}");
    e.strengths.body = 0.0;
    assert_eq!(level(&mut e, 40.0, 0.1), (0, 0));
    // Hurt, the heart is a warning and stays.
    let (_, hurt) = run(&mut e, 50.0, &Snapshot { heart: 110.0, ..foot(0.25) }, &none, [0, 0]);
    assert!(hurt > 60, "{hurt}");
}
