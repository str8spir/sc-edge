use sc_edge::buttons::bit;
use sc_edge::map::{self, key, x, Context, Mapper, Out, Place, Sheet};
use sc_edge::pad::Input;

struct Rig {
    m: Mapper,
    t: f64,
    held: u32,
    place: Place,
    pull: [u8; 2],
    sticks: [u8; 4],
}

fn rig(context: Context) -> Rig {
    let m = Mapper::new(map::read(map::OWN).unwrap());
    let mut r = Rig { m, t: 10.0, held: 0, place: Place { context, ..Place::default() }, pull: [0; 2], sticks: [128; 4] };
    r.run(0.05);
    r
}

impl Rig {
    /// Runs for `secs` and collects everything that was ever down.
    fn run(&mut self, secs: f64) -> Out {
        let mut all = Out::default();
        let mut left = secs;
        while left > 0.0 {
            self.t += 0.008;
            left -= 0.008;
            let out = self.m.step(self.t, &Input { pull: self.pull, buttons: self.held, sticks: self.sticks, touch: None, motion: None, clock: None }, self.place.clone());
            all.pad.buttons |= out.pad.buttons;
            all.mouse |= out.mouse;
            all.wheel += out.wheel;
            all.moved = (all.moved.0 + out.moved.0, all.moved.1 + out.moved.1);
            (all.pad.l2, all.pad.r2, all.pad.sticks) = (out.pad.l2, out.pad.r2, out.pad.sticks);
            for k in out.keys {
                if !all.keys.contains(&k) {
                    all.keys.push(k);
                }
            }
        }
        all
    }
    fn down(&mut self, b: &str) {
        for n in b.split('+') {
            self.held |= bit(n);
        }
    }
    fn up(&mut self, b: &str) {
        for n in b.split('+') {
            self.held &= !bit(n);
        }
    }
    fn tap(&mut self, b: &str) -> Out {
        self.down(b);
        let mut a = self.run(0.1);
        self.up(b);
        let z = self.run(0.6);
        a.pad.buttons |= z.pad.buttons;
        for k in z.keys {
            if !a.keys.contains(&k) {
                a.keys.push(k);
            }
        }
        a
    }
}

fn keys(names: &[&str]) -> Vec<map::Key> {
    names.iter().map(|n| key(n).unwrap()).collect()
}

#[test]
fn use_is_a_held_f_everywhere() {
    for c in [Context::Foot, Context::Ship, Context::Turret, Context::Car, Context::Eva, Context::Seated, Context::Safe] {
        let mut r = rig(c);
        r.down("triangle");
        assert_eq!(r.run(1.0).keys, keys(&["f"]), "{c:?}");
        assert_eq!(r.m.step(r.t, &Input { buttons: r.held, ..Input::default() }, r.place.clone()).keys, keys(&["f"]));
        r.up("triangle");
        assert!(r.run(0.05).pad.buttons == 0);
        assert!(r.m.step(r.t + 0.1, &Input::default(), r.place.clone()).keys.is_empty());
    }
}

#[test]
fn only_its_own_buttons_work_in_the_inventory() {
    let mut r = rig(Context::Bag);
    for (b, want) in [("square", 2), ("cross", 1)] {
        r.down(b);
        let out = r.run(0.2);
        assert_eq!((out.mouse, out.pad.buttons), (want, 0), "{b}");
        r.up(b);
        r.run(0.6);
    }
    assert_eq!(r.tap("circle").keys, keys(&["esc"]));
    for b in ["mute", "l1", "left", "right", "options", "create", "back-left"] {
        let out = r.tap(b);
        assert_eq!((out.keys.len(), out.mouse, out.pad.buttons), (0, 0, 0), "{b}");
    }
    // Shift goes down before the click does.
    r.down("triangle");
    let first = r.m.step(r.t + 0.008, &Input { buttons: r.held, ..Input::default() }, r.place.clone());
    assert_eq!((first.keys, first.mouse), (keys(&["lshift"]), 0));
    r.t += 0.008;
    let later = r.run(0.2);
    assert_eq!((later.keys, later.mouse), (keys(&["lshift"]), 1));
}

#[test]
fn one_press_one_action() {
    let mut r = rig(Context::Ship);
    let out = r.tap("up");
    assert_eq!((out.keys, out.pad.buttons), (keys(&["t"]), 0), "lock target, and no D-pad besides");
    r.down("up");
    assert_eq!(r.run(0.62).keys, keys(&["lalt", "t"]), "held: unlock only");
    assert!(r.run(0.2).keys.is_empty(), "a tap, though the pad stays down");
    assert!(r.run(3.0).keys.is_empty(), "and only one");
    r.up("up");
    assert!(r.run(0.5).keys.is_empty());

    // A button with a second press waits for it, and then sends only that.
    let mut r = rig(Context::Ship);
    r.down("cross");
    r.run(0.08);
    r.up("cross");
    r.run(0.08);
    r.down("cross");
    let out = r.run(0.1);
    assert_eq!((out.keys, out.pad.buttons), (vec![], 0), "it could still be the brake");
    r.up("cross");
    assert_eq!(r.run(0.8).keys, keys(&["b"]), "master mode wants B held a second");
    r.run(0.5);
    assert!(r.run(0.5).keys.is_empty());
    let out = r.tap("cross");
    assert_eq!((out.keys, out.pad.buttons), (vec![], 0), "alone, nothing: the game's A is Use");
}

#[test]
fn mobiglas_takes_over_in_a_vehicle_until_closed() {
    for seat in [Context::Ship, Context::Car, Context::Turret, Context::Seated] {
        let mut r = rig(seat);
        assert_eq!(r.tap("ps").keys, keys(&["f1"]));
        r.run(0.5);
        assert_eq!(r.m.place().context, Context::Mobi, "{seat:?}");
        // The ship's news does not close it.
        r.place.tags = vec!["quantum"];
        r.run(0.5);
        assert_eq!(r.m.place().context, Context::Mobi, "{seat:?}");
        let flying = r.m.step(r.t + 0.008, &Input { sticks: [255, 128, 128, 128], pull: [0, 255], ..Input::default() }, r.place.clone());
        r.t += 0.008;
        assert_eq!(flying.pad.sticks, [0; 4], "{seat:?}: nothing flies or drives");
        assert_eq!(flying.pad.r2, 0, "{seat:?}: no firing");
        assert_eq!(r.tap("circle").keys, keys(&["esc"]));
        r.run(0.5);
        assert_eq!(r.m.place().context, seat);
    }
}

#[test]
fn combinations() {
    let mut r = rig(Context::Ship);
    r.down("l1");
    r.run(0.2);
    r.down("circle");
    let out = r.run(1.0);
    assert_eq!(out.keys, keys(&["y"]), "held: leave the seat");
    assert_eq!(out.pad.buttons & x::B, 0, "without circle's own action");
}

#[test]
fn ship_power_is_on_r1() {
    let mut r = rig(Context::Ship);
    let alone = r.tap("r1");
    assert_eq!((alone.pad.buttons, alone.mouse, alone.keys), (0, 0, vec![]), "R1 never reaches the game");
    r.down("r1");
    r.run(0.3);
    let once = r.tap("cross");
    assert_eq!((once.keys, once.pad.buttons), (vec![], 0), "one tap changes nothing");
    r.down("cross");
    r.run(0.08);
    r.up("cross");
    r.run(0.08);
    r.down("cross");
    assert_eq!(r.run(0.1).keys, keys(&["i"]), "twice: engines");
    r.up("cross");
    r.run(0.6);
    r.down("square");
    r.run(0.8);
    assert_eq!(r.tap("up").keys, keys(&["f5"]), "weapons up");
    assert_eq!(r.tap("down").keys, keys(&["lalt", "f5"]), "weapons down");
    r.down("left");
    r.run(0.05);
    r.up("left");
    assert_eq!(r.run(1.0).keys, keys(&["f5"]), "max keeps the key down");
    r.run(0.5);
    assert_eq!(r.tap("right").keys, keys(&["f8"]));
    r.up("square");
    r.run(0.3);
    assert_eq!(r.tap("triangle").keys, keys(&["ralt", "r"]), "ready state");
    let once = r.tap("l1");
    assert_eq!((once.keys, once.pad.buttons), (vec![], 0), "one slip does not switch the ship off");
    r.run(0.5);
    r.down("l1");
    r.run(0.08);
    r.up("l1");
    r.run(0.08);
    r.down("l1");
    assert_eq!(r.run(0.1).keys, keys(&["u"]), "power off and on");
    r.up("l1");
    r.run(0.4);
    // Both paddles let go of everything and send nothing.
    r.down("back-left+back-right");
    r.run(0.2);
    r.up("back-left+back-right");
    assert!(r.tap("cross").keys.is_empty());
}

#[test]
fn a_car_steers_with_the_left_stick_only() {
    let mut r = rig(Context::Car);
    r.sticks = [255, 0, 128, 0];
    r.pull = [0, 100];
    let out = r.run(0.2);
    assert_eq!((out.pad.sticks[0] > 30000, out.pad.sticks[1]), (true, (188i32 * 32767 / 255) as i16));
    assert_eq!((out.keys, out.pad.l2, out.pad.r2), (vec![], 0, 0), "no W or S");
    // Past the click: full throttle and boost.
    r.pull = [0, 220];
    let out = r.run(0.2);
    assert_eq!((out.pad.sticks[1], out.keys.len()), (32767, 1));
    assert!(out.moved.1 < -50 && out.pad.sticks[3] == 0, "right stick is the mouse alone");
    r.pull = [200, 0];
    let back = r.run(0.1);
    assert!(back.keys.is_empty() && back.pad.sticks[1] < -20000, "L2 pulls it back");
    r.down("back-right");
    assert_eq!(r.run(0.1).mouse, 1);
}

#[test]
fn nothing_of_the_car_stays_outside_it() {
    let mut r = rig(Context::Car);
    r.pull = [0, 255];
    r.down("back-right+l3");
    r.run(0.2);
    r.place = Place { context: Context::Eva, ..Place::default() };
    let out = r.m.step(r.t + 0.01, &Input { pull: r.pull, buttons: r.held, ..Input::default() }, r.place.clone());
    assert!(out.keys.is_empty() && out.mouse == 0, "{out:?}");
    assert_eq!(out.pad.r2, 255, "the trigger is just a trigger again");
    // The buttons still down do nothing until pressed anew.
    r.t += 0.01;
    assert!(r.run(0.3).keys.is_empty());
    r.up("back-right+l3");
    r.run(0.1);
    r.down("back-right");
    assert_eq!(r.run(0.1).keys, keys(&["space"]));
}

#[test]
fn a_shot_waits_for_its_point() {
    let mut r = rig(Context::Turret);
    r.place.r2_point = Some(90);
    r.pull = [0, 80];
    assert_eq!(r.run(0.05).mouse, 0);
    r.pull = [0, 95];
    let out = r.run(0.05);
    assert_eq!((out.mouse, out.pad.r2), (1, 0), "a left click, and no trigger to step the weapon groups");
    r.pull = [0, 70];
    assert_eq!(r.run(0.05).mouse, 1, "no stutter at the point");
    r.pull = [0, 40];
    assert_eq!(r.run(0.05).mouse, 0);
}

#[test]
fn vr_has_its_own_two_and_only_there() {
    for context in [Context::Foot, Context::Ship, Context::Car, Context::Turret, Context::Mobi, Context::Bag, Context::Menu] {
        let mut r = rig(context);
        r.down("mute");
        r.run(0.5);
        assert_eq!(r.tap("r3").keys, keys(&[]), "{context:?}, no headset");
        r.place.vr = true;
        assert_eq!(r.tap("r3").keys, keys(&["num5"]), "{context:?}: recenter");
        r.down("r3");
        assert!(r.run(0.3).keys.is_empty(), "{context:?}: not yet either");
        assert_eq!(r.run(0.5).keys, keys(&["lalt", "num5"]), "{context:?}: theater mode");
        r.up("r3");
        assert!(r.run(0.3).pad.buttons == 0, "{context:?}");
        assert_eq!(r.tap("square").keys, keys(&["lbracket"]), "{context:?}: the others are as ever");
        r.place.vr = false;
        assert_eq!(r.tap("r3").keys, keys(&[]), "{context:?}, headset off");
    }
}

#[test]
fn layers() {
    let mut r = rig(Context::Ship);
    r.down("mute");
    r.run(0.5);
    assert_eq!(r.m.sheet, Sheet::Comms);
    assert_eq!(r.tap("square").keys, keys(&["lbracket"]), "accept, and no decoy besides");
    r.down("r2");
    r.pull = [0, 200];
    let out = r.run(0.3);
    assert!(out.wheel >= 1 && out.pad.r2 == 0);
    r.up("r2");
    r.pull = [0, 0];
    r.up("mute");
    r.run(0.1);
    assert_eq!(r.m.sheet, Sheet::Main);

    r.down("create");
    r.run(0.9);
    assert_eq!(r.m.sheet, Sheet::Camera);
    assert_eq!(r.tap("fn-left").keys, keys(&["f4", "num1"]));
    r.sticks = [128, 128, 255, 128];
    assert!(r.run(0.2).keys.contains(&key("z").unwrap()), "the right stick turns the camera");
    r.sticks = [128; 4];
    r.up("create");
    r.run(0.1);
    assert_eq!(r.m.sheet, Sheet::Main);
    assert_eq!(r.tap("create").keys, keys(&["f4"]), "a tap changes the view");
}

#[test]
fn circle_on_foot_is_back_and_leaves_no_menu_behind() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    assert_eq!(r.tap("circle").keys, keys(&["esc"]));
    r.run(0.4);
    assert!(!r.m.esc_menu && r.m.place().context == Context::Foot);
    r.down("triangle");
    r.run(2.4);
    r.up("triangle");
    r.run(0.2);
    assert!(r.m.latched, "Use locks after it");
}

/// The microphone: only Mute with R1, never a button that happens to do nothing.
#[test]
fn only_the_voice_button_listens() {
    let others = ["cross", "circle", "square", "triangle", "up", "down", "left", "right", "l1", "r1", "l2", "r2", "l3", "r3", "create", "options", "fn-left", "fn-right", "back-left", "back-right", "touchpad"];
    let mut silent = 0;
    for (context, tags) in [(Context::Foot, vec!["hands"]), (Context::Foot, vec!["tractor"]), (Context::Foot, vec!["weapon"]), (Context::Foot, vec!["item"]), (Context::Foot, vec!["inventory"]), (Context::Eva, vec!["hands"]), (Context::Ship, vec!["flying"]), (Context::Car, vec![]), (Context::Menu, vec!["mobiglas"])] {
        for layer in ["", "mute", "l1", "r1", "create"] {
            for b in others {
                let mut r = rig(context);
                r.place.tags = tags.clone();
                r.run(0.05);
                if !layer.is_empty() {
                    r.down(layer);
                    r.run(0.1);
                }
                if b == layer {
                    continue;
                }
                r.down(b);
                r.run(0.6);
                assert_eq!(r.m.listening(), layer == "mute" && b == "r1", "{context:?} {tags:?} {layer}+{b}");
                assert!(!r.m.holding("sc-edge/voice") || r.m.listening());
                silent += 1;
            }
        }
    }
    assert!(silent > 800, "{silent}");
}

#[test]
fn holding_ps_does_nothing_more() {
    let mut r = rig(Context::Foot);
    r.down("ps");
    let out = r.run(2.0);
    assert_eq!((r.m.sheet, out.pad.buttons), (Sheet::Main, 0));
}

#[test]
fn contacts_is_a_screen_of_its_own_and_the_games_menu_does_not_take_mobiglas() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    r.tap("ps");
    r.run(0.4);
    // The game calls a tab a menu.
    r.place = Place { context: Context::Menu, tags: vec![], ..Place::default() };
    r.run(0.4);
    assert_eq!(r.m.place().context, Context::Mobi);
    assert_eq!(r.tap("right").keys, keys(&["f11"]));
    r.run(0.4);
    assert!(r.m.place().tags.contains(&"contacts"));
    assert!(r.tap("triangle").keys.is_empty(), "no star map from here");
    r.down("square");
    assert_eq!(r.run(0.1).mouse, 2, "right click");
    r.up("square");
    r.down("l2");
    r.pull = [255, 0];
    let out = r.run(0.3);
    assert!(out.mouse == 0 && out.wheel < 0, "scrolls down");
    r.up("l2");
    r.pull = [0, 0];
    r.run(0.3);
    assert_eq!(r.tap("circle").keys, keys(&["esc"]));
}

#[test]
fn use_held_leaves_the_right_stick_to_scroll() {
    let mut r = rig(Context::Foot);
    r.down("triangle");
    r.run(0.5);
    r.sticks = [128, 128, 128, 0];
    let out = r.run(0.6);
    assert!(out.wheel > 0 && out.pad.sticks[3] == 0 && out.moved == (0, 0));
}

#[test]
fn empty_hands_have_no_lean_and_no_repool() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    assert!(r.tap("fn-left").keys.is_empty());
    r.tap("square");
    assert!(r.tap("square").keys.is_empty());
    r.place.tags = vec!["weapon"];
    r.run(0.05);
    assert_eq!(r.tap("fn-left").keys, keys(&["q"]));
}

#[test]
fn the_off_switch() {
    let mut r = rig(Context::Car);
    r.down("create+options");
    r.run(1.2);
    assert!(r.m.off);
    r.up("create+options");
    r.run(0.1);
    r.pull = [0, 200];
    r.down("triangle");
    let out = r.run(0.1);
    assert_eq!((out.keys, out.pad.r2, out.pad.buttons), (vec![], 200, x::Y), "a plain pad");
    r.up("triangle");
    r.down("create+options");
    r.run(1.2);
    assert!(!r.m.off);
}

#[test]
fn l1_is_never_late_and_twice_is_nothing_more() {
    let mut r = rig(Context::Foot);
    r.down("l1");
    let out = r.run(0.02);
    assert_eq!((out.pad.buttons, out.keys), (x::LB, vec![]));
    r.up("l1");
    r.run(0.08);
    r.down("l1");
    let out = r.run(0.05);
    assert_eq!((out.pad.buttons, out.keys), (x::LB, vec![]));
}

#[test]
fn both_paddles_look_round_a_ship_in_either_order_and_push_nothing() {
    for (first, second) in [("back-left", "back-right"), ("back-right", "back-left")] {
        let mut r = rig(Context::Ship);
        r.down(first);
        r.run(0.1);
        r.down(second);
        r.run(0.02);
        let input = Input { buttons: r.held | bit("fn-left"), sticks: [128, 20, 255, 128], ..Input::default() };
        r.m.step(r.t + 0.01, &input, r.place.clone());
        let out = r.m.step(r.t + 0.02, &input, r.place.clone());
        assert!(out.keys.contains(&key("z").unwrap()) && out.keys.contains(&key("lctrl").unwrap()) && out.keys.len() == 2, "{:?}", out.keys);
        assert!(out.pad.sticks[2] > 30000 && out.pad.sticks[1] > 20000, "the view turns and the ship still flies: {:?}", out.pad.sticks);
        // One let go before the other: no strafing out of it.
        r.up(first);
        let out = r.run(0.2).keys;
        assert!(!out.contains(&key("q").unwrap()) && !out.contains(&key("e").unwrap()), "{out:?}");
        r.up(second);
        r.run(0.05);
        assert_eq!(r.run(0.2).keys, vec![]);
    }
}

#[test]
fn cross_held_brakes_and_twice_is_the_master_mode_alone() {
    let mut r = rig(Context::Ship);
    r.down("cross");
    assert_eq!(r.run(0.15).keys, vec![], "a tap brakes nothing");
    assert_eq!(r.run(0.1).keys, keys(&["x"]));
    assert_eq!(r.run(3.0).keys, keys(&["x"]), "for as long as it is held");
    assert!(r.m.holding("spaceship_movement/v_space_brake"));
    r.up("cross");
    assert_eq!(r.run(0.6).keys, vec![]);
    assert!(!r.m.holding("spaceship_movement/v_space_brake"));
    r.down("cross");
    r.run(0.1);
    r.up("cross");
    r.run(0.1);
    r.down("cross");
    assert_eq!(r.run(0.1).keys, vec![]);
    r.up("cross");
    assert_eq!(r.run(0.3).keys, keys(&["b"]), "no brake with it");
    r.run(2.0);
    // Braking in bursts: a tap and then a hold is the brake, not the master mode.
    r.down("cross");
    r.run(0.15);
    r.up("cross");
    r.run(0.1);
    r.down("cross");
    assert_eq!(r.run(0.6).keys, keys(&["x"]));
    r.up("cross");
    assert_eq!(r.run(1.5).keys, vec![], "and nothing after it");
}

#[test]
fn the_touchpad_is_a_mouse() {
    let mut r = rig(Context::Menu);
    let at = |x, y| Input { touch: Some((1, x, y)), ..Input::default() };
    assert_eq!(r.m.step(11.0, &at(500, 500), r.place.clone()).moved, (0, 0), "where it lands moves nothing");
    assert_eq!(r.m.step(11.01, &at(530, 480), r.place.clone()).moved, (30, -20));
    assert_eq!(r.m.step(11.02, &Input::default(), r.place.clone()).moved, (0, 0));
    assert_eq!(r.m.step(11.03, &at(900, 100), r.place.clone()).moved, (0, 0), "no jump when it lands again");
    r.t = 12.0;
    r.down("touchpad");
    assert_eq!(r.run(0.05).mouse, 1);
}

#[test]
fn the_fire_mode_button_goes_to_the_game_and_the_resync_does_not() {
    let mut m = Mapper::new(map::read(map::OWN).unwrap());
    let place = || Place { context: Context::Foot, tags: vec!["weapon"], ..Place::default() };
    let input = |names: &[&str]| Input { buttons: names.iter().fold(0, |a, n| a | bit(n)), sticks: [128; 4], ..Input::default() };
    m.step(0.01, &input(&["left"]), place());
    // A hold is the med pen wheel, so the tap counts on letting go.
    let out = m.step(0.1, &input(&[]), place());
    assert_eq!((out.pad.buttons, out.keys, m.mode_steps), (0, keys(&["b"]), 1));
    m.step(0.5, &input(&[]), place());
    m.step(0.6, &input(&["l1"]), place());
    let out = m.step(0.61, &input(&["l1", "create"]), place());
    assert_eq!((out.pad.buttons, out.keys.len(), m.mode_steps), (x::LB, 0, 2));
}

#[test]
fn on_foot_a_swipe_scrolls() {
    let mut m = Mapper::new(map::read(map::OWN).unwrap());
    let place = || Place { context: Context::Foot, tags: vec!["hands"], ..Place::default() };
    let at = |y| Input { touch: Some((1, 900, y)), ..Input::default() };
    m.step(0.0, &at(800), place());
    let out = m.step(0.01, &at(500), place());
    assert_eq!((out.wheel, out.moved), (2, (0, 0)));
}

#[test]
fn a_click_with_use_held_keeps_use_down() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.held = bit("triangle");
    r.run(0.1);
    r.held |= bit("touchpad");
    let out = r.run(0.1);
    assert_eq!(out.mouse, 1);
    assert!(out.keys.contains(&key("f").unwrap()), "use stays down");
    r.held = 0;
    r.run(0.5);
}

#[test]
fn the_touchpad_is_the_mouse_on_a_screen_it_opened_until_that_is_closed() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.1);
    assert!(r.tap("touchpad").keys.is_empty(), "the pad no longer opens the inventory");
    r.down("l1");
    r.run(0.05);
    r.down("triangle");
    let out = r.run(0.1);
    r.held = 0;
    r.run(0.3);
    assert!(out.keys.contains(&key("i").unwrap()), "L1 + Triangle does");
    assert!(r.m.cursor());
    r.held = bit("touchpad");
    let out = r.run(0.1);
    assert_eq!((out.mouse, out.keys.len()), (1, 0), "there it clicks");
    r.held = 0;
    r.run(0.1);
    r.held = bit("l1");
    r.run(0.05);
    r.held |= bit("triangle");
    r.run(0.1);
    r.held = 0;
    r.run(0.1);
    assert!(!r.m.cursor(), "closed by the same key");
    r.held = bit("l1");
    r.run(0.05);
    r.held |= bit("touchpad");
    r.run(0.1);
    r.held = 0;
    r.run(0.1);
    assert!(r.m.cursor(), "flipped by hand");
}

#[test]
fn a_drawn_gun_makes_the_pad_fine_aim() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["weapon"];
    r.down("touchpad");
    let out = r.run(0.1);
    assert_eq!((out.mouse, out.keys), (1, keys(&[])), "a press fires, it does not open the inventory");
}

#[test]
fn square_twice_repools_and_once_reloads() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["weapon"];
    r.down("square");
    r.run(0.05);
    r.up("square");
    r.run(0.05);
    r.down("square");
    let out = r.run(0.05);
    assert_eq!((out.keys, out.pad.buttons), (keys(&["r"]), 0), "each press is R, so two of them are the game's repool");
}

#[test]
fn the_camera_holds_f4_while_it_zooms() {
    let mut r = rig(Context::Foot);
    r.down("create");
    r.run(0.6);
    r.down("r2");
    r.pull = [0, 200];
    let out = r.run(0.4);
    assert!(out.keys.contains(&key("f4").unwrap()) && out.wheel > 0);
    r.up("r2");
    r.pull = [0, 0];
    r.run(0.4);
    assert!(!r.run(0.1).keys.contains(&key("f4").unwrap()));
}

#[test]
fn a_held_pad_is_the_interaction_mode_with_empty_hands() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    r.down("touchpad");
    assert_eq!(r.run(0.6).keys, keys(&["f"]));
    assert!(r.m.cursor());
    r.down("cross");
    let out = r.run(0.2);
    assert_eq!((out.mouse, out.pad.buttons), (1, 0));
    r.up("cross");
    r.up("touchpad");
    r.run(0.6);
    assert!(!r.m.interacting() && !r.m.cursor());
}

#[test]
fn the_triggers_scroll_the_inventory_faster_the_deeper() {
    let mut r = rig(Context::Bag);
    r.pull = [0, 90];
    let gentle = r.run(1.0).wheel;
    r.pull = [0, 255];
    let hard = r.run(1.0).wheel;
    assert!(gentle > 0 && hard > 2 * gentle, "{gentle} {hard}");
    r.pull = [255, 0];
    assert!(r.run(0.5).wheel < 0);
}

#[test]
fn what_was_taken_off_stays_off() {
    let binds = map::read(map::OWN).unwrap();
    assert!(!binds.iter().any(|b| matches!(&b.act, map::Act::Keys(k) if k.contains(&key("backspace").unwrap()))));
    assert!(!binds.iter().any(|b| b.label == "grenade" && b.how == map::How::DoubleAlso));
}

#[test]
fn a_drawn_gun_keeps_fire_mode_on_d_pad_left_and_aiming_cannot_put_it_away() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["weapon"];
    r.run(0.05);
    let out = r.tap("left");
    assert_eq!((out.keys, out.pad.buttons, r.m.mode_steps), (keys(&["b"]), 0, 1));
    assert_eq!(r.tap("up").keys, keys(&["1"]), "up calls the rifle");
    r.down("l2");
    r.run(0.1);
    assert_eq!(r.tap("up").pad.buttons, x::UP, "up zooms");
    assert_eq!(r.tap("right").keys, keys(&["u"]));
    assert_eq!(r.tap("left").keys, keys(&["b"]));
    for b in ["down", "l3", "ps"] {
        let out = r.tap(b);
        assert_eq!((out.keys, out.pad.buttons), (vec![], 0), "{b} while aiming");
    }
}

#[test]
fn empty_hands_left_does_nothing() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    assert_eq!(r.tap("left").pad.buttons, 0);
    assert_eq!(r.tap("up").keys, keys(&["1"]));
}

#[test]
fn d_pad_down_twice_is_the_med_pen() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    r.down("down");
    r.run(0.08);
    r.up("down");
    r.run(0.08);
    r.down("down");
    let mut out = r.run(0.08);
    r.up("down");
    out.keys.extend(r.run(0.6).keys);
    assert!(out.keys.contains(&key("4").unwrap()) && out.pad.buttons & x::DOWN == 0);
    assert_eq!(r.tap("down").pad.buttons, x::DOWN);
}

#[test]
fn the_medical_gun_heals_on_r2_and_turns_on_d_pad_left() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["medical"];
    r.run(0.05);
    r.down("r2");
    r.pull = [0, 220];
    let out = r.run(0.2);
    assert_eq!((out.mouse, out.pad.r2), (1, 0));
    r.up("r2");
    r.pull = [0, 0];
    r.run(0.1);
    assert_eq!(r.tap("left").keys, keys(&["b"]));
    assert_eq!(r.m.mode_steps, 0);
}

#[test]
fn the_tractor_has_two_beams_and_the_triggers_for_distance() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["tractor"];
    r.run(0.05);
    for (b, mouse) in [("r1", 1), ("l1", 2)] {
        r.down(b);
        let out = r.run(0.2);
        assert_eq!((out.mouse, out.pad.buttons), (mouse, 0), "{b}");
        r.up(b);
        assert_eq!(r.run(0.1).mouse, 0);
    }
    for (b, pull, sign) in [("r2", [0, 220], 1), ("l2", [220, 0], -1)] {
        r.down(b);
        r.pull = pull;
        let out = r.run(1.0);
        assert!(out.wheel * sign > 2, "{b}: {}", out.wheel);
        assert_eq!((out.pad.l2, out.pad.r2), (0, 0));
        r.up(b);
        r.pull = [0, 0];
        r.run(0.1);
    }
    // No extras with the beam in hand: L1 and D-pad down is no flashlight.
    r.down("l1");
    r.run(0.1);
    assert!(!r.tap("down").keys.contains(&key("t").unwrap()));
}


#[test]
fn the_left_paddle_taps_to_crouch_and_holds_to_go_prone_and_circle_is_free() {
    let mut r = rig(Context::Foot);
    assert_eq!(r.tap("back-left").keys, keys(&["lctrl"]));
    r.down("back-left");
    assert_eq!(r.run(0.7).keys, keys(&["c"]));
    r.up("back-left");
    r.run(0.6);
    let out = r.tap("circle");
    assert_eq!((out.keys, out.pad.buttons), (keys(&["esc"]), 0), "Circle is back");
}

#[test]
fn rotate_obj_is_a_layer_of_its_own() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["tractor"];
    r.run(0.05);
    let step = |r: &mut Rig, touch: Option<(u8, u16, u16)>| {
        r.t += 0.008;
        r.m.step(r.t, &Input { buttons: r.held, touch, sticks: r.sticks, ..Input::default() }, r.place.clone())
    };
    for n in 0..20 {
        let out = step(&mut r, Some((1, 500 + n * 20, 500)));
        assert!(out.keys.is_empty() && out.mouse == 0, "outside the layer a swipe only aims");
    }
    step(&mut r, None);
    r.down("up");
    r.run(0.4);
    assert_eq!(r.m.sheet, Sheet::Rotate);
    let mut moved = 0;
    for n in 0..20 {
        let out = step(&mut r, Some((2, 500 + n * 20, 500)));
        assert_eq!(out.keys, keys(&["r"]));
        moved += out.moved.0;
    }
    assert!(moved > 0, "the finger turns it finely");
    step(&mut r, None);
    r.sticks = [128, 128, 255, 128];
    let out = r.run(0.3);
    assert!(out.moved.0 > 100 && out.pad.sticks[2] == 0, "the right stick turns it, and not the view");
    r.sticks = [128; 4];
    r.pull = [0, 120];
    let light = r.run(1.0).wheel;
    r.pull = [0, 255];
    let deep = r.run(1.0).wheel;
    assert!(light > 0 && deep > light, "the deeper the trigger the faster");
    r.pull = [0, 0];
    r.up("up");
    r.run(0.3);
    assert!(r.m.sheet == Sheet::Main && r.run(0.05).keys.is_empty());
}

#[test]
fn a_press_right_after_a_layer_closes_is_a_slip() {
    let mut r = rig(Context::Ship);
    r.down("mute");
    r.run(0.5);
    r.up("mute");
    r.run(0.05);
    assert!(r.tap("square").keys.is_empty());
    assert!(!r.tap("square").keys.is_empty());
}

#[test]
fn in_interaction_mode_only_its_own_buttons_act() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    r.down("triangle");
    r.run(0.6);
    for (b, mouse) in [("cross", 1), ("square", 2), ("r3", 4), ("circle", 0)] {
        r.down(b);
        let out = r.run(0.2);
        assert_eq!((out.mouse, out.pad.buttons), (mouse, 0), "{b}");
        r.up(b);
        r.run(0.2);
    }
    let out = r.tap("up");
    assert_eq!((out.keys, out.pad.buttons), (keys(&["f"]), 0));
}

#[test]
fn the_dpad_holds_open_the_games_wheels() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    for (button, tap, hold) in [("right", "3", "g"), ("up", "1", "1")] {
        assert_eq!(r.tap(button).keys, keys(&[tap]));
        r.down(button);
        let out = r.run(1.0);
        assert!(out.keys.contains(&key(hold).unwrap()) && r.m.wheel_open, "{button}");
        r.up(button);
        r.run(0.6);
        assert!(!r.m.wheel_open);
    }
    r.down("left");
    assert_eq!(r.run(1.0).keys, keys(&["4"]));
    r.sticks = [128, 128, 255, 128];
    let out = r.run(0.2);
    assert!(out.moved.0 > 0 && out.pad.sticks[2] == 0, "the right stick picks in the wheel");
}

#[test]
fn triangle_held_three_seconds_stays_until_pressed_again_or_both_paddles() {
    for leave in ["triangle", "back-left+back-right"] {
        let mut r = rig(Context::Foot);
        r.down("triangle");
        assert_eq!(r.run(3.3).keys, keys(&["f"]));
        r.up("triangle");
        assert_eq!(r.run(0.5).keys, keys(&["f"]), "locked");
        r.down("cross");
        assert_eq!(r.run(0.2).mouse, 1);
        r.up("cross");
        r.run(0.2);
        r.down("r2");
        r.pull = [0, 220];
        let out = r.run(0.3);
        assert!(out.wheel > 0 && out.mouse == 0 && out.pad.r2 == 0, "R2 zooms, it does not click or fire");
        r.up("r2");
        r.pull = [0, 0];
        r.run(0.2);
        r.down(leave);
        let out = r.run(0.2);
        assert!(!r.m.latched && !out.keys.contains(&key("space").unwrap()), "{leave}: {:?}", out.keys);
        r.up(leave);
        r.run(0.5);
        assert!(r.run(0.1).keys.is_empty());
    }
}

#[test]
fn a_short_hold_of_triangle_does_not_lock() {
    let mut r = rig(Context::Foot);
    r.down("triangle");
    r.run(1.0);
    r.up("triangle");
    assert!(r.run(0.2).keys.len() <= 1 && !r.m.latched);
    assert!(r.run(0.2).keys.is_empty());
}

#[test]
fn mobiglas_is_a_panel_of_its_own_and_both_paddles_close_it() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["hands"];
    r.run(0.05);
    assert_eq!(r.tap("ps").keys, keys(&["f1"]));
    assert_eq!(r.m.place().context, Context::Mobi);
    for b in ["square", "up", "l1", "options", "mute"] {
        let out = r.tap(b);
        assert!(out.keys.is_empty() && out.pad.buttons == 0, "{b}: {:?}", out.keys);
    }
    assert_eq!(r.tap("cross").keys, vec![]);
    r.down("back-left");
    assert!(r.run(0.02).keys.is_empty());
    r.down("back-right");
    let out = r.run(0.3);
    assert_eq!(out.keys, keys(&["esc"]), "back, and neither paddle crouches or jumps");
    r.up("back-left+back-right");
    r.run(0.3);
    assert_eq!(r.m.place().context, Context::Foot);
    assert!(!r.m.panel_open());
}

#[test]
fn a_quick_press_still_moves_a_stack_over() {
    let mut r = rig(Context::Bag);
    r.down("triangle");
    let early = r.run(0.03);
    r.up("triangle");
    assert_eq!((early.keys, early.mouse), (keys(&["lshift"]), 0), "Shift first");
    let late = r.run(0.3);
    assert_eq!(late.mouse, 1);
    r.run(0.1);
    assert!(r.run(0.1).keys.is_empty());
}

#[test]
fn the_advanced_camera_stays_and_holds_f4() {
    let mut r = rig(Context::Foot);
    r.down("create");
    r.run(0.9);
    r.tap("touchpad");
    r.up("create");
    r.run(0.2);
    assert_eq!(r.m.sheet, Sheet::AdvCam);
    assert_eq!(r.tap("up").keys, keys(&["f4", "num1"]));
    r.tap("circle");
    assert_eq!(r.m.sheet, Sheet::Main);
    assert!(r.run(0.1).keys.is_empty());
}

#[test]
fn the_waits_come_from_the_controls_file() {
    let w = map::timing(map::OWN).unwrap();
    assert_eq!((w.hold, w.double, w.latch), (Some(0.5), Some(0.35), Some(2.0)));
    assert_eq!(map::timing("[timing]\nlatch = 1.5").unwrap().latch, Some(1.5));
    assert!(map::timing("[timing]\nlatsh = 1.5").is_err());
}

#[test]
fn a_vehicle_locks_interaction_and_goes_on_driving() {
    let mut r = rig(Context::Car);
    r.down("triangle");
    r.run(2.4);
    r.up("triangle");
    r.run(0.2);
    assert!(r.m.latched);
    r.pull = [0, 200];
    let out = r.run(0.2);
    assert!(out.pad.sticks[1] > 20000 && out.keys == keys(&["f"]));
    r.down("cross");
    assert_eq!(r.run(0.2).mouse, 1);
    r.up("cross");
    r.run(0.2);
    r.down("up");
    let up = r.run(0.2);
    assert!(up.wheel > 0 && up.pad.buttons == 0);
    r.up("up");
    r.run(0.2);
    r.tap("triangle");
    assert!(!r.m.latched);
}

#[test]
fn a_held_layer_cannot_outlast_a_reset() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["tractor"];
    r.run(0.05);
    r.down("up");
    r.run(0.4);
    assert_eq!(r.m.sheet, Sheet::Rotate);
    r.m.release();
    r.run(0.2);
    r.up("up");
    assert!(r.run(0.2).keys.is_empty() || r.run(0.2).keys.is_empty());
    assert_eq!(r.m.sheet, Sheet::Main);
}

#[test]
fn the_tractor_is_put_away_by_d_pad_down_and_cross_does_nothing() {
    let mut r = rig(Context::Foot);
    r.place.tags = vec!["tractor"];
    r.run(0.05);
    let cross = r.tap("cross");
    assert_eq!((cross.keys, cross.pad.buttons), (vec![], 0));
    r.down("down");
    r.run(0.05);
    r.up("down");
    assert_eq!(r.run(0.4).pad.buttons, x::X);
    assert_eq!(r.run(0.5).pad.buttons, x::X, "held long enough for the game");
    r.run(0.3);
    assert_eq!(r.run(0.2).pad.buttons, 0);
}

#[test]
fn a_shift_click_lets_the_button_go_before_shift() {
    let mut r = rig(Context::Bag);
    r.down("triangle");
    r.run(0.05);
    r.up("triangle");
    r.run(0.23);
    let late = r.m.step(r.t + 0.008, &Input::default(), r.place.clone());
    assert_eq!((late.keys, late.mouse), (keys(&["lshift"]), 0));
}

#[test]
fn a_vehicle_sends_no_unlisted_d_pad_to_the_game() {
    let mut r = rig(Context::Car);
    for b in ["left", "up", "down"] {
        assert_eq!(r.tap(b).pad.buttons, 0, "{b}");
    }
    assert_eq!(r.tap("right").pad.buttons, x::RS, "the horn is all it sends");
}

#[test]
fn both_paddles_brake_in_zero_g() {
    let mut r = rig(Context::Eva);
    r.down("back-left");
    r.run(0.1);
    r.down("back-right");
    assert_eq!(r.run(0.3).keys, keys(&["x"]));
}

#[test]
fn the_brake_in_zero_g_comes_with_nothing_before_it() {
    // One paddle a moment after the other, as thumbs do: Ctrl before X would be another key to the game.
    for (first, second) in [("back-left", "back-right"), ("back-right", "back-left")] {
        for wait in [0.0, 0.016, 0.04, 0.055] {
            let mut r = rig(Context::Eva);
            r.down(first);
            let mut all = if wait > 0.0 { r.run(wait).keys } else { vec![] };
            r.down(second);
            all.extend(r.run(1.0).keys);
            assert_eq!(all, keys(&["x"]), "{first}, {second} {wait} s later");
            r.up(first);
            all = r.run(0.03).keys;
            r.up(second);
            all.extend(r.run(0.3).keys);
            assert!(all.iter().all(|k| *k == key("x").unwrap()), "{first} up first");
        }
    }
    // One alone still thrusts, also when it is only tapped.
    let mut r = rig(Context::Eva);
    assert_eq!(r.tap("back-left").keys, keys(&["lctrl"]));
    r.down("back-right");
    r.run(0.1);
    assert_eq!(r.run(0.3).keys, keys(&["space"]));
    r.up("back-right");
    r.run(0.3);
    // Cross held, as in a ship.
    r.down("cross");
    r.run(0.25);
    assert_eq!(r.run(0.5).keys, keys(&["x"]));
}

#[test]
fn a_note_leaves_nothing_for_the_game() {
    for context in [Context::Foot, Context::Eva, Context::Ship] {
        for first_up in ["mute", "cross"] {
            let mut r = rig(context);
            r.down("mute");
            r.run(0.3);
            r.down("cross");
            let mut out = vec![r.run(1.0)];
            r.up(first_up);
            out.push(r.run(0.3));
            r.up("mute+cross");
            out.push(r.run(0.5));
            assert!(out.iter().all(|o| o.keys.is_empty() && o.pad.buttons == 0), "{context:?}, {first_up} up first");
        }
    }
}

#[test]
fn strafing_comes_up_above_the_ship_strip() {
    let mut r = rig(Context::Ship);
    let mut hud = sc_edge::hud::Hud::default();
    r.down("back-left+fn-right");
    r.run(1.0);
    let panel = hud.step(r.t, r.held, &r.m, true, false);
    let panel = { let _ = panel; hud.step(r.t + 1.0, r.held, &r.m, true, false) };
    assert!(panel.chips.iter().all(|c| !c.label.starts_with("strafe")));
    assert_eq!(panel.pops.len(), 2, "{:?}", panel.pops);
}

#[test]
fn mining_keeps_r1_for_the_laser() {
    let mut r = rig(Context::Ship);
    r.place = Place { context: Context::Ship, tags: vec!["mining"], ..Place::default() };
    r.run(0.5);
    assert_eq!(r.tap("r1").pad.buttons, x::RB);
}

#[test]
fn options_takes_up_the_menu_controls_and_gives_them_back() {
    let mut r = rig(Context::Foot);
    r.tap("options");
    r.down("square");
    assert_eq!(r.run(0.2).mouse, 2, "right click in the game's menu");
    r.up("square");
    r.run(0.5);
    r.tap("options");
    r.down("square");
    assert_eq!(r.run(0.2).mouse, 0, "back on foot");
}

#[test]
fn ship_interaction_locks_like_on_foot() {
    let mut r = rig(Context::Ship);
    r.down("triangle");
    r.run(3.5);
    r.up("triangle");
    assert_eq!(r.run(0.5).keys, keys(&["f"]), "stays in interaction mode");
    r.down("square");
    assert_eq!(r.run(0.2).mouse, 2);
    r.up("square");
    r.run(0.3);
    let out = r.tap("circle");
    assert_eq!((out.mouse, out.pad.buttons), (0, 0), "back, and nothing else");
    assert!(r.run(0.5).keys.is_empty() && !r.m.latched);
    // Triangle again leaves it as well.
    r.down("triangle");
    r.run(3.5);
    r.up("triangle");
    r.run(0.3);
    r.tap("triangle");
    assert!(r.run(0.5).keys.is_empty() && !r.m.latched);
}

#[test]
fn the_ship_setup_menu_takes_the_dpad_and_gives_it_back() {
    let mut r = rig(Context::Ship);
    r.down("r1");
    r.run(0.1);
    r.tap("touchpad");
    r.up("r1");
    r.run(0.3);
    assert!(r.m.menu.is_some(), "open");
    assert_eq!(r.tap("right").keys, keys(&[]), "choosing sends nothing");
    r.down("cross");
    let out = r.run(0.3);
    assert_eq!((out.keys, out.pad.buttons), (keys(&["lalt", "g"]), 0), "missiles reset, and no master mode");
    r.up("cross");
    r.run(0.3);
    assert_eq!(r.tap("circle").pad.buttons, 0, "closes, no decouple");
    assert!(r.m.menu.is_none());
    assert_eq!(r.tap("up").keys, keys(&["t"]), "the D-pad is the ship's again");
}

#[test]
fn both_stick_clicks_hide_the_hud_and_reach_nothing_else() {
    let mut r = rig(Context::Ship);
    r.down("r3");
    r.run(0.03);
    r.down("l3");
    let out = r.run(0.5);
    assert_eq!((out.keys, out.pad.buttons), (vec![], 0), "no ping, boost or horn");
    assert_eq!(std::mem::take(&mut r.m.asked), vec!["hud"], "once");
    r.up("r3");
    r.up("l3");
    let out = r.run(0.3);
    assert!(out.keys.is_empty() && r.m.asked.is_empty());

    // Alone, right stick click pings in a ship and the pad's own click never reaches the game.
    r.down("r3");
    let out = r.run(0.5);
    assert_eq!((out.keys, out.pad.buttons), (keys(&["tab"]), 0));
    r.up("r3");
    r.run(0.3);
    let out = r.tap("r3");
    assert_eq!((out.keys, out.pad.buttons), (keys(&["tab"]), 0), "a short click too");
    r.run(0.5);
    r.tap("up");
    assert_eq!(r.tap("up").keys, keys(&["t"]), "up twice is just lock twice: no subtarget");
}

#[test]
fn a_key_that_changes_the_situation_itself_is_down_long_enough() {
    // PS opens mobiGlas, and from the next step on it is another situation, where PS means nothing.
    let mut r = rig(Context::Foot);
    r.down("ps");
    r.run(0.05);
    assert_eq!(r.run(0.008).keys.len(), 1, "F1 for a whole tap");
    r.run(0.05);
    assert!(r.run(0.1).keys.is_empty());
    r.held = 0;
    r.run(0.6);
    // The same with Circle, which closes the game's menu and in a ship means something else.
    let mut r = rig(Context::Ship);
    r.tap("options");
    r.run(0.6);
    r.down("circle");
    r.run(0.05);
    assert_eq!(r.run(0.008).keys, keys(&["esc"]));
    r.run(0.05);
    let out = r.run(0.1);
    assert_eq!((out.keys, out.pad.buttons), (vec![], 0));
}

#[test]
fn a_quick_click_of_both_sticks_is_still_only_for_the_hud() {
    for (context, first, last) in [(Context::Foot, "l3", "r3"), (Context::Ship, "r3", "l3"), (Context::Car, "l3", "r3")] {
        let mut r = rig(context);
        r.down("l3+r3");
        let mut out = r.run(0.04);
        r.up(first);
        let gap = r.run(0.02);
        r.up(last);
        let after = r.run(0.5);
        out.keys.extend(gap.keys.into_iter().chain(after.keys));
        assert_eq!((out.keys, gap.pad.buttons | after.pad.buttons), (vec![], 0), "{context:?}: no sprint, boost or ping");
        assert_eq!(std::mem::take(&mut r.m.asked), vec!["hud"], "{context:?}");
    }
}

#[test]
fn the_games_menu_does_not_outlast_the_game() {
    // Options opens the menu, and from there back to the title screen: the next life starts without it.
    let mut r = rig(Context::Foot);
    r.tap("options");
    assert_eq!(r.m.place().context, Context::Menu);
    r.place = Place::default();
    r.run(1.0);
    r.place = Place { context: Context::Foot, ..Place::default() };
    r.run(0.1);
    assert_eq!(r.m.place().context, Context::Menu, "a short gap in the data changes nothing");
    r.place = Place::default();
    r.run(8.0);
    r.place = Place { context: Context::Foot, ..Place::default() };
    r.run(0.1);
    assert_eq!(r.m.place().context, Context::Foot);
}

#[test]
fn the_touchpad_holds_the_use_key_of_your_own_binding() {
    let mut own = rig(Context::Foot);
    for b in own.m.binds.iter_mut().filter(|b| b.game == "player_choice/pc_interaction_mode" && b.act == map::Act::Keys(keys(&["f"]))) {
        b.act = map::Act::Keys(keys(&["h"]));
    }
    own.place.tags = vec!["hands"];
    own.run(0.1);
    own.down("touchpad");
    assert_eq!(own.run(0.8).keys, keys(&["h"]));
}

#[test]
fn a_key_windows_did_not_let_go_of_is_let_go_of_again() {
    use map::{Down, Stroke};
    let (a, b) = (key("q").unwrap(), key("f").unwrap());
    let mut down = Down::default();
    let held = Out { keys: vec![a, b], mouse: 1, ..Out::default() };
    assert!(down.adds(&held) && down.follow(&held, |_| true));
    assert!(!down.adds(&held) && !down.adds(&Out { moved: (3, 3), ..held.clone() }) && down.adds(&Out { wheel: 1, ..held.clone() }));
    // Windows takes nothing for a moment (its password question is up, say).
    assert!(!down.follow(&Out::default(), |_| false));
    let mut sent = Vec::new();
    assert!(down.follow(&Out::default(), |s| {
        sent.push(s);
        true
    }));
    assert_eq!(sent, [Stroke::Key(b, false), Stroke::Key(a, false), Stroke::Mouse(1, false)]);
    // A press it refused is made as soon as it takes one, and only while it is still held.
    assert!(!down.follow(&held, |_| false) && down.adds(&held));
    assert!(down.follow(&Out::default(), |_| panic!("nothing is down")));
}
