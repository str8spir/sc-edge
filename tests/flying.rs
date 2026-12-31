//! What came with 0.26.0: tilting to aim, gun groups, the limiter by swipe, the wall before a jump, triggers
//! let go first, inputs held back, and the game's own commands.
use sc_edge::buttons::bit;
use sc_edge::direct::{Service, COMMANDS};
use sc_edge::draw::{design_key, Design, DESIGNS};
use sc_edge::engine::Engine;
use sc_edge::feel::Effect;
use sc_edge::gamelog::Held;
use sc_edge::hud::{mark, Facts, Hud};
use sc_edge::map::{self, key, Act, Context, Down, Mapper, Out, Place, Sheet, Stroke, XPad};
use sc_edge::menu;
use sc_edge::pad::Input;
use sc_edge::snapshot::{self, Quantum, Role, Ship, Snapshot};
use sc_telemetry_client::{stream, Passphrase};
use sc_telemetry_mock::MockServer;
use sc_telemetry_proto::v1::TriggerGameActionStatus as Status;
use std::time::{Duration, Instant};

struct Rig {
    m: Mapper,
    t: f64,
    now: Input,
    place: Place,
}

const FLAT: [i16; 3] = [0, 8192, 0];

fn rig(context: Context, tags: &[&'static str]) -> Rig {
    let mut r = Rig { m: Mapper::new(map::read(map::OWN).unwrap()), t: 10.0, now: Input { sticks: [128; 4], ..Input::default() }, place: Place { context, tags: tags.to_vec(), ..Place::default() } };
    r.run(0.3);
    r
}

impl Rig {
    fn step(&mut self) -> Out {
        self.t += 0.004;
        self.m.step(self.t, &self.now, self.place.clone())
    }
    fn run(&mut self, secs: f64) -> Vec<Out> {
        (0..(secs / 0.004).round() as usize).map(|_| self.step()).collect()
    }
    fn press(&mut self, b: &str) {
        self.now.buttons = b.split('+').fold(0, |a, n| a | bit(n));
    }
    /// A finger from one height to another in a tenth of a second or so.
    fn swipe(&mut self, from: u16, to: u16) -> Vec<Out> {
        let mut all = Vec::new();
        for i in 0..=25 {
            let y = f32::from(from) + (f32::from(to) - f32::from(from)) * i as f32 / 25.0;
            self.now.touch = Some((1, 900, y as u16));
            all.push(self.step());
        }
        self.now.touch = None;
        all.extend(self.run(0.5));
        all
    }
    /// Turns the pad to the right and up for half a second.
    fn tilt(&mut self) -> (i32, i32) {
        self.now.motion = Some(([328, -656, 0], FLAT));
        let sum = self.run(0.5).iter().fold((0, 0), |a, o| (a.0 + o.moved.0, a.1 + o.moved.1));
        self.now.motion = Some(([0; 3], FLAT));
        sum
    }
}

fn wheel(all: &[Out]) -> i32 {
    all.iter().map(|o| o.wheel).sum()
}

fn alt() -> map::Key {
    key("lalt").unwrap()
}

// ---- tilting ----

#[test]
fn tilting_aims_only_with_a_gun_and_l2() {
    let mut r = rig(Context::Foot, &["weapon"]);
    assert_eq!(r.tilt(), (0, 0), "L2 not held");
    r.now.pull = [255, 0];
    r.run(0.1);
    let (x, y) = r.tilt();
    // 40 and 20 degrees a second for half a second, ten steps a degree, less the first moment.
    assert!((150..=200).contains(&x) && (-100..=-75).contains(&y), "{x} {y}");
    let mut hands = rig(Context::Foot, &["hands"]);
    hands.now.pull = [255, 0];
    assert_eq!(hands.tilt(), (0, 0), "no gun");
    let mut ship = rig(Context::Ship, &["flying"]);
    ship.now.pull = [255, 0];
    assert_eq!(ship.tilt(), (0, 0), "the mouse steers a ship");
}

#[test]
fn tilting_follows_its_settings() {
    let mut r = rig(Context::Turret, &[]);
    r.now.pull = [255, 0];
    r.run(0.1);
    assert!(r.tilt().0 > 100);
    r.m.play.invert = [true, true];
    let (x, y) = r.tilt();
    assert!(x < -100 && y > 50, "{x} {y}");
    r.m.play.gyro_turret = false;
    assert_eq!(r.tilt(), (0, 0));
    let mut off = rig(Context::Foot, &["weapon"]);
    off.now.pull = [255, 0];
    off.m.play.gyro = 0.0;
    off.run(0.1);
    assert_eq!(off.tilt(), (0, 0));
}

#[test]
fn tilting_leaves_layers_and_interaction_alone() {
    let mut r = rig(Context::Foot, &["weapon"]);
    r.now.pull = [255, 0];
    r.press("triangle");
    r.run(0.2);
    assert_eq!(r.tilt(), (0, 0), "the finger is the cursor there");
    r.press("mute");
    r.run(0.4);
    assert_eq!(r.m.sheet, Sheet::Comms);
    assert_eq!(r.tilt(), (0, 0));
}

#[test]
fn the_right_stick_and_the_tilt_never_aim_at_once() {
    for (context, tags) in [(Context::Foot, &["weapon"][..]), (Context::Turret, &[])] {
        let mut r = rig(context, tags);
        r.now.pull = [255, 0];
        r.run(0.1);
        assert!(r.tilt().0 > 100);
        // The stick pushed while the pad turns: only the stick, as ever.
        r.now.motion = Some(([328, -656, 0], FLAT));
        r.now.sticks[2] = 220;
        let both = r.run(0.3);
        assert!(both.iter().all(|o| o.moved == (0, 0) && o.pad.sticks[2] > 20000), "{context:?}");
        // Let go: a moment of neither, then the tilt.
        r.now.sticks[2] = 128;
        let after = r.run(0.5);
        assert!(after.iter().all(|o| o.moved == (0, 0) || o.pad.sticks[2] == 0));
        assert!(after[..30].iter().all(|o| o.moved == (0, 0)) && after.iter().map(|o| o.moved.0).sum::<i32>() > 80);
        // A stick that does not quite rest in the middle is no push, and the game does not hear of it.
        r.now.sticks[2] = 134;
        assert!(r.run(0.3).iter().all(|o| o.pad.sticks[2] == 0));
        // Tilting switched off: the stick alone, however little.
        r.m.play.gyro = 0.0;
        assert!(r.run(0.1).iter().all(|o| o.moved == (0, 0) && o.pad.sticks[2] > 1000));
        // Both at once: then both as the mouse.
        r.m.play = map::Play { gyro_waits: false, ..Default::default() };
        r.now.sticks[2] = 220;
        let all = r.run(0.3);
        assert!(all.iter().all(|o| o.pad.sticks[2] == 0) && all.iter().map(|o| o.moved.0).sum::<i32>() > 150, "{context:?}");
        // Not aiming: the stick is the stick.
        r.now.pull = [0, 0];
        r.run(0.1);
        assert!(r.run(0.1).iter().all(|o| o.moved == (0, 0) && o.pad.sticks[2] > 20000));
    }
}

// ---- gun groups ----

#[test]
fn gun_groups_go_by_one_step_of_the_wheel() {
    let mut r = rig(Context::Ship, &["flying"]);
    r.press("r1");
    r.run(0.2);
    r.press("r1+right");
    let long = r.run(1.5);
    assert_eq!(wheel(&long), -1, "held long, still one group on");
    assert!(long.iter().all(|o| !o.keys.contains(&alt()) && o.pad.buttons == 0));
    r.press("r1");
    r.run(0.3);
    r.press("r1+left");
    assert_eq!(wheel(&r.run(0.3)), 1);
}

#[test]
fn the_hud_names_the_gun_group() {
    let mut r = rig(Context::Ship, &["flying"]);
    r.press("r1");
    r.run(0.4);
    let mut hud = Hud::default();
    hud.step(r.t, r.now.buttons, &r.m, true, false);
    let mut p = hud.step(r.t + 0.5, r.now.buttons, &r.m, true, false);
    mark(&mut p, &Facts { nav: Some(false), group: Some("all weapons".into()), ..Facts::default() });
    let labels: Vec<&str> = p.chips.iter().map(|c| c.label.as_str()).collect();
    assert!(labels.contains(&"gun group: all") && labels.contains(&"previous group"), "{labels:?}");
}

// ---- the speed limiter ----

#[test]
fn a_swipe_sets_the_limiter_with_alt_down_all_the_while() {
    let mut r = rig(Context::Ship, &["flying"]);
    let up = r.swipe(900, 300);
    assert_eq!(wheel(&up), 4, "600 of 1080 at 130 a step");
    assert!(up.iter().filter(|o| o.wheel != 0).all(|o| o.keys.contains(&alt()) && o.wheel.abs() == 1));
    // Alt is there first, and gone in the end.
    let first = up.iter().position(|o| o.keys.contains(&alt())).unwrap();
    let step = up.iter().position(|o| o.wheel != 0).unwrap();
    assert!((step - first) as f64 * 0.004 >= 0.035, "{first} {step}");
    assert!(!up.last().unwrap().keys.contains(&alt()));
    assert_eq!(r.m.limited.unwrap().0, 4);
    assert!(std::mem::take(&mut r.m.ticked));
    r.run(1.5);
    assert_eq!(wheel(&r.swipe(300, 700)), -3);
}

#[test]
fn a_key_pressed_while_swiping_is_not_pressed_with_alt() {
    let mut r = rig(Context::Ship, &["flying"]);
    let mut down = Down::default();
    let mut strokes = Vec::new();
    let mut follow = |o: &Out, strokes: &mut Vec<Stroke>| {
        down.follow(o, |s| {
            strokes.push(s);
            true
        });
    };
    for i in 0..60 {
        r.now.touch = Some((1, 900, 900 - i * 12));
        // Request hangar without Alt is the gear; a tap goes out as the button is let go.
        r.now.buttons = if (20..26).contains(&i) { bit("square") } else { 0 };
        let o = r.step();
        follow(&o, &mut strokes);
    }
    r.now.touch = None;
    for o in r.run(0.6) {
        follow(&o, &mut strokes);
    }
    let h = key("h").unwrap();
    let at = strokes.iter().position(|s| *s == Stroke::Key(h, true)).expect("the decoy goes out");
    let alts = strokes[..at].iter().filter(|s| matches!(s, Stroke::Key(k, _) if *k == alt())).last();
    assert!(matches!(alts, Some(Stroke::Key(_, false))), "Alt up before H: {strokes:?}");
    assert!(!strokes.iter().any(|s| matches!(s, Stroke::Wheel(w) if w.abs() > 1)));
    // Nothing is left down.
    let mut held = std::collections::HashSet::new();
    for s in &strokes {
        if let Stroke::Key(k, d) = s {
            if *d { held.insert(*k); } else { held.remove(k); }
        }
    }
    assert!(held.is_empty(), "{held:?}");
}

#[test]
fn a_swipe_is_only_for_ships_and_can_be_off() {
    let mut r = rig(Context::Ship, &["flying"]);
    r.m.play.limiter = 0.0;
    assert_eq!(wheel(&r.swipe(900, 300)), 0);
    let mut sideways = rig(Context::Ship, &["flying"]);
    for i in 0..40 {
        sideways.now.touch = Some((1, 400 + i * 20, 600 - i * 5));
        sideways.step();
    }
    assert_eq!(wheel(&sideways.run(0.3)), 0, "across is not up");
    let mut r1 = rig(Context::Ship, &["flying"]);
    r1.press("r1");
    assert_eq!(wheel(&r1.swipe(900, 300)), 0, "a layer is held");
    for (c, tags) in [(Context::Turret, &[][..]), (Context::Car, &[]), (Context::Seated, &[])] {
        let all = rig(c, tags).swipe(900, 300);
        assert!(all.iter().all(|o| !o.keys.contains(&alt())), "{c:?}");
    }
}

// ---- the wall before a jump ----

fn waiting() -> Snapshot {
    let ship = Ship { name: "Gladius".into(), class: "AEGS_Gladius".into(), master: 1, spool: 1.0, calibration: 1.0, quantum: Quantum::Aligning as i32, ..Ship::default() };
    Snapshot { in_game: true, place: snapshot::Place::Seat, role: Role::Pilot as i32, health: Some(1.0), heart: 70.0, ship: Some(ship), ..Snapshot::default() }
}

#[test]
fn a_jump_starts_only_at_the_end_of_r2() {
    let mut e = Engine::default();
    let s = waiting();
    let step = |e: &mut Engine, t: f64, pull: u8| {
        for i in 0..50 {
            e.step(t + f64::from(i) * 0.01, Some(&s), &Held::empty(), [0, pull]);
        }
        e.step(t + 0.5, Some(&s), &Held::empty(), [0, pull])
    };
    let waits = step(&mut e, 0.0, 60);
    let point = waits.r2_point.expect("a wall");
    assert!(point >= 225, "{point}");
    assert!(matches!(waits.out.r2, Effect::Break { from: 6, to: 8, .. }), "{:?}", waits.out.r2);
    let mut r = rig(Context::Ship, &["flying"]);
    r.place.r2_point = waits.r2_point;
    r.now.pull = [0, 200];
    assert!(r.run(0.5).iter().all(|o| o.mouse == 0 && o.pad.r2 == 0), "short of the wall");
    r.now.pull = [0, 255];
    assert!(r.run(0.5).last().unwrap().mouse == 1, "held down past it");
    r.now.pull = [0, 190];
    assert_eq!(r.run(0.1).last().unwrap().mouse, 0);
    // Pulled lightly as the drive gets ready: it does not go off by itself.
    let mut early = rig(Context::Ship, &["flying"]);
    early.now.pull = [0, 120];
    assert_eq!(early.run(0.2).last().unwrap().mouse, 1);
    early.place.r2_point = Some(point);
    assert_eq!(early.run(0.2).last().unwrap().mouse, 0);
    let mut off = Engine::default();
    off.wall = false;
    let light = step(&mut off, 0.0, 60);
    assert!(light.r2_point.is_none() && matches!(light.out.r2, Effect::Break { from: 2, .. }));
}

#[test]
fn the_wall_is_only_there_while_the_drive_waits() {
    let mut e = Engine::default();
    let mut s = waiting();
    for (what, change) in [
        ("under way", (|v: &mut Ship| v.quantum = Quantum::Traveling as i32) as fn(&mut Ship)),
        ("still spooling", |v| v.spool = 0.5),
        ("in SCM", |v| v.master = 2),
    ] {
        s.ship = waiting().ship;
        change(s.ship.as_mut().unwrap());
        let step = e.step(1.0, Some(&s), &Held::empty(), [0, 0]);
        assert!(step.r2_point.is_none_or(|p| p < 225), "{what}");
    }
}

// ---- let go first ----

#[test]
fn a_trigger_held_as_mobiglas_closes_waits_to_be_let_go() {
    for (place, tags) in [(Context::Foot, vec!["weapon"]), (Context::Ship, vec!["flying"]), (Context::Turret, vec![])] {
        let mut r = rig(Context::Mobi, &[]);
        r.now.pull = [255, 255];
        assert_ne!(wheel(&r.run(0.5)), 0, "it scrolls there");
        r.place = Place { context: place, tags, ..Place::default() };
        let after = r.run(1.0);
        assert!(after.iter().all(|o| o.pad.r2 == 0 && o.pad.l2 == 0 && o.mouse == 0), "{place:?}");
        // One let go counts again at once, the other still waits.
        r.now.pull = [255, 0];
        r.run(0.05);
        r.now.pull = [255, 255];
        let o = r.run(0.05).pop().unwrap();
        assert!(o.pad.l2 == 0 && (o.pad.r2 == 255 || o.mouse == 1), "{place:?} {o:?}");
        r.now.pull = [0, 0];
        r.run(0.05);
        r.now.pull = [255, 0];
        assert_eq!(r.run(0.05).pop().unwrap().pad.l2, 255, "{place:?}");
    }
}

#[test]
fn comms_and_interaction_hand_back_no_trigger_either() {
    for b in ["mute", "triangle"] {
        let mut r = rig(Context::Foot, &["weapon"]);
        r.press(b);
        r.run(0.4);
        r.now.pull = [0, 255];
        r.run(0.3);
        r.press("cross");
        r.now.buttons = 0;
        assert!(r.run(0.5).iter().all(|o| o.pad.r2 == 0), "{b}");
        r.now.pull = [0, 0];
        r.run(0.05);
        r.now.pull = [0, 255];
        assert_eq!(r.run(0.05).pop().unwrap().pad.r2, 255, "{b}");
    }
}

#[test]
fn sights_held_since_before_stay_up_after_a_quick_use_or_a_layer() {
    for (b, long) in [("triangle", 0.1), ("triangle", 0.8), ("mute", 0.6)] {
        let mut r = rig(Context::Foot, &["weapon"]);
        r.now.pull = [255, 0];
        r.run(0.3);
        r.press(b);
        r.run(long);
        r.now.buttons = 0;
        assert_eq!(r.run(0.6).pop().unwrap().pad.l2, 255, "{b} {long}");
        // Let go in between it is a new pull, and has to wait.
        r.press(b);
        r.run(0.4);
        r.now.pull = [0, 0];
        r.run(0.1);
        r.now.pull = [255, 0];
        r.run(0.1);
        r.now.buttons = 0;
        assert_eq!(r.run(0.6).pop().unwrap().pad.l2, 0, "{b} {long}");
    }
}

#[test]
fn a_trigger_that_stays_what_it_is_goes_on() {
    // From the gun to the scanner and back is no screen that closed.
    let mut r = rig(Context::Ship, &["flying"]);
    r.now.pull = [0, 255];
    r.run(0.2);
    r.place.tags = vec!["missiles"];
    assert_eq!(r.run(0.1).pop().unwrap().mouse, 1);
}

// ---- another window in front ----

#[test]
fn another_window_gets_nothing_and_the_game_a_still_pad() {
    let out = Out { pad: XPad { buttons: 1, l2: 9, r2: 200, sticks: [100; 4] }, keys: vec![alt()], mouse: 1, moved: (3, 4), wheel: 1 };
    assert_eq!(out.clone().held_back(true, true), Out::default());
    let as_before = out.clone().held_back(true, false);
    assert!(as_before.pad == out.pad && as_before.keys.is_empty() && as_before.mouse == 0 && as_before.moved == (0, 0) && as_before.wheel == 0);
    assert_eq!(out.clone().held_back(false, true), out, "inputs wanted in every window: the pad's too");
    assert_eq!(out.clone().held_back(false, false), out);
}

// ---- the game's own commands ----

/// Runs until `done` or for three seconds.
fn until(mut done: impl FnMut() -> bool) -> bool {
    let from = Instant::now();
    while from.elapsed() < Duration::from_secs(3) {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

struct Game {
    _on: tokio::runtime::Runtime,
    mock: MockServer,
    service: Service,
    _task: stream::GameTask,
}

fn game(actions: &[(&str, &str)], says: Status) -> Game {
    let on = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let mock = on.block_on(async { MockServer::builder().passphrase("test").actions(actions.iter().copied()).trigger_status(says).hang().start().await });
    let (senders, receivers) = stream::channels();
    let _in = on.enter();
    let dial = stream::Dial { addr: mock.addr().to_string(), passphrase: Passphrase::parse("test").unwrap(), after_rejection: false, fast_until: None };
    let _task = stream::spawn(dial, senders);
    let mut service = Service::new(receivers.channel.clone(), receivers.actions.clone(), on.handle().clone());
    assert!(until(|| !service.ready(|_| true).is_empty()), "the game's list came");
    drop(_in);
    Game { _on: on, mock, service, _task }
}

#[test]
fn gear_goes_to_the_game_by_name_and_no_key_goes_out() {
    let mut g = game(&[("v_toggle_landing_system", "spaceship_movement"), ("v_eject", "seat_general")], Status::Ok);
    let ready = g.service.ready(|_| true);
    assert_eq!(ready.iter().collect::<Vec<_>>(), ["v_toggle_landing_system"], "only what the app uses, and never eject");
    let mut r = rig(Context::Ship, &["flying"]);
    r.m.direct = ready;
    r.press("down");
    let mut out = r.run(0.1);
    r.press("mute");
    r.now.buttons = 0;
    out.extend(r.run(0.6));
    assert!(out.iter().all(|o| o.keys.is_empty()), "no key");
    assert_eq!(r.m.orders.len(), 1);
    for (name, act) in std::mem::take(&mut r.m.orders) {
        g.service.send(name, Some(act));
    }
    let mut news = Vec::new();
    assert!(until(|| { news.extend(g.service.news()); !news.is_empty() }));
    assert_eq!(g.mock.counters().trigger_calls, ["v_toggle_landing_system"]);
    assert!(news[0].instead.is_none() && news[0].line.starts_with("Landing gear: the game took it"), "{news:?}");
}

#[test]
fn a_refused_command_goes_out_as_its_key_and_later_only_as_that() {
    let mut g = game(&[("v_lights", "lights_controller"), ("v_flightready", "spaceship_general")], Status::Failed);
    let mut r = rig(Context::Ship, &["flying"]);
    r.m.direct = g.service.ready(|_| true);
    assert!(r.m.direct.contains("v_lights"));
    for turn in 0..2 {
        g.service.send("v_lights".into(), Some(Act::Keys(vec![key("l").unwrap()])));
        let mut news = Vec::new();
        assert!(until(|| { news.extend(g.service.news()); !news.is_empty() }));
        let act = news.pop().unwrap().instead.expect("its key");
        r.m.fall_back(r.t, act);
        assert!(r.run(0.1).iter().any(|o| o.keys == [key("l").unwrap()]), "turn {turn}");
    }
    assert_eq!(g.service.ready(|_| true), ["v_flightready".to_owned()].into(), "twice is enough, and only for that one");
}

#[test]
fn a_command_the_game_blocks_now_is_dropped() {
    for (says, word) in [(Status::Filtered, "takes no such command now"), (Status::RateLimited, "too soon")] {
        let mut g = game(&[("v_lights", "lights_controller")], says);
        g.service.send("v_lights".into(), Some(Act::Keys(vec![key("l").unwrap()])));
        let mut news = Vec::new();
        assert!(until(|| { news.extend(g.service.news()); !news.is_empty() }));
        assert!(news[0].instead.is_none() && news[0].line.contains(word), "{news:?}");
        assert!(!g.service.ready(|_| true).is_empty());
    }
}

#[test]
fn switched_off_commands_are_keys_as_before() {
    let mut g = game(&[("v_lights", "lights_controller"), ("v_flightready", "spaceship_general")], Status::Ok);
    let ready = g.service.ready(|c| c != "v_lights");
    assert!(!ready.contains("v_lights") && ready.contains("v_flightready"));
    let mut r = rig(Context::Ship, &["flying"]);
    r.m.direct = ready;
    r.press("left");
    r.run(0.1);
    r.now.buttons = 0;
    assert!(r.run(0.6).iter().any(|o| o.keys == [key("l").unwrap()]));
    assert!(r.m.orders.is_empty());
}

#[test]
fn every_command_of_the_table_is_one_the_window_lists() {
    let binds = map::read(map::OWN).unwrap();
    let known = |c: &str| COMMANDS.iter().any(|k| k.0 == c);
    let used: Vec<&str> = binds.iter().map(|b| b.cmd.as_str()).chain(menu::SHIP.iter().map(|r| r.cmd)).filter(|c| !c.is_empty()).collect();
    for c in &used {
        assert!(known(c), "{c} has no name in the window");
    }
    for (c, _) in COMMANDS {
        assert!(used.contains(c), "{c} is on no button");
        assert!(!c.contains("eject") && !c.contains("self_destruct"), "{c}");
    }
}

#[test]
fn a_spoken_command_uses_it_only_where_the_row_is_for() {
    let mut r = rig(Context::Ship, &["flying"]);
    r.m.direct = ["v_toggle_landing_system", "v_power_toggle"].map(String::from).into();
    r.m.say(r.t, "key:n", "");
    assert_eq!(r.m.orders.len(), 1);
    // U on foot is the laser, not the ship's power.
    let mut foot = rig(Context::Foot, &["weapon"]);
    foot.m.direct = r.m.direct.clone();
    foot.m.say(foot.t, "key:u", "");
    assert!(foot.m.orders.is_empty());
    assert!(foot.run(0.1).iter().any(|o| o.keys == [key("u").unwrap()]));
}

#[test]
fn the_setup_menu_shows_what_only_the_game_can_do_while_it_can() {
    let menu = menu::Menu { kind: menu::Kind::Ship, at: 0, vr: false };
    let bare = menu.rows(&Default::default());
    assert!(bare.iter().all(|r| r.act != "none") && !bare.is_empty());
    let more = menu.rows(&["v_weapon_pip_toggle_lead_lag".to_owned()].into());
    assert_eq!(more.len(), bare.len() + 1);
    let mut r = rig(Context::Ship, &["flying"]);
    r.m.direct = ["v_weapon_pip_toggle_lead_lag".to_owned()].into();
    r.press("r1+touchpad");
    r.run(0.1);
    r.press("r1");
    r.now.buttons = 0;
    r.run(0.1);
    for _ in 0..bare.len() {
        r.press("right");
        r.run(0.05);
        r.now.buttons = 0;
        r.run(0.05);
    }
    // The game goes away meanwhile: the row is gone, and Cross on nothing does nothing.
    let mut gone = r.m.direct.clone();
    std::mem::swap(&mut gone, &mut r.m.direct);
    r.m.direct.clear();
    r.press("cross");
    r.run(0.05);
    r.now.buttons = 0;
    r.run(0.05);
    assert!(r.m.orders.is_empty());
    r.m.direct = gone;
    r.press("cross");
    r.run(0.05);
    assert_eq!(r.m.orders.first().map(|o| o.0.as_str()), Some("v_weapon_pip_toggle_lead_lag"));
}

// ---- a design per situation ----

#[test]
fn each_situation_has_its_own_design_setting() {
    assert_eq!(design_key(Context::Foot), design_key(Context::Eva));
    assert_eq!(design_key(Context::Ship), design_key(Context::Turret));
    assert_ne!(design_key(Context::Foot), design_key(Context::Ship));
    // Screens over it have none: the HUD keeps the one they were opened in.
    for c in [Context::Mobi, Context::Bag, Context::Menu, Context::Safe] {
        assert_eq!(design_key(c), None, "{c:?}");
    }
    let page = std::fs::read_to_string("pages/hud.toml").unwrap();
    for (name, d) in DESIGNS {
        assert_eq!(Design::named(name), d);
        assert!(page.matches(&format!("\"{name}\"")).count() >= 4, "{name}");
    }
    for c in [Context::Foot, Context::Ship, Context::Car] {
        let key = design_key(c).unwrap().strip_prefix("hud.").unwrap();
        assert!(page.contains(&format!("key = \"{key}\"")), "{key}");
    }
}

// ---- found by the review of 0.26.0 ----

#[test]
fn a_gun_group_step_right_after_a_swipe_goes_out_without_alt() {
    let mut r = rig(Context::Ship, &["flying"]);
    r.swipe(200, 700);
    // The next swipe is on its way as R1 and D-pad right are pressed.
    let mut all = Vec::new();
    for i in 0..=20 {
        r.now.touch = Some((2, 900, 200 + i * 40));
        all.push(r.step());
        if all.last().unwrap().wheel != 0 {
            break;
        }
    }
    r.now.touch = None;
    r.press("r1+right");
    let after = r.run(0.4);
    let at = after.iter().position(|o| o.wheel < 0 && !o.keys.contains(&alt()));
    assert!(at.is_some(), "one step for the group");
    assert!(after.iter().filter(|o| o.wheel != 0).all(|o| !o.keys.contains(&alt())), "none with Alt down");
}

#[test]
fn switched_off_nothing_waits_to_be_let_go() {
    let mut r = rig(Context::Mobi, &[]);
    r.now.pull = [0, 255];
    r.run(0.3);
    r.press("create+options");
    r.run(2.5);
    assert!(r.m.off);
    r.press("options");
    r.now.buttons = 0;
    r.place = Place { context: Context::Ship, tags: vec!["flying"], ..Place::default() };
    r.run(0.3);
    assert_eq!(r.m.pulls([0, 255]), [0, 255]);
}

#[test]
fn a_refused_command_presses_no_key_into_a_screen() {
    let mut r = rig(Context::Ship, &["flying"]);
    r.m.fall_back(r.t, Act::Keys(vec![key("n").unwrap()]));
    assert!(r.run(0.2).iter().any(|o| o.keys.contains(&key("n").unwrap())));
    let mut r = rig(Context::Mobi, &[]);
    r.m.fall_back(r.t, Act::Keys(vec![key("n").unwrap()]));
    assert!(r.run(0.2).iter().all(|o| o.keys.is_empty()));
}
