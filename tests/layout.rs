//! One function, one button: the button table keeps its own rules, in every situation.
use sc_edge::buttons::{bit, label};
use sc_edge::map::{self, Act, Bind, Context, How, Mapper, Out, Place, Sheet};
use sc_edge::pad::Input;
use std::collections::BTreeMap;

const PLAY: [(Context, &[&str]); 7] = [
    (Context::Foot, &["hands"]), (Context::Foot, &["weapon"]), (Context::Eva, &["weapon"]), (Context::Eva, &["hands"]),
    (Context::Ship, &["flying"]), (Context::Car, &[]), (Context::Turret, &[]),
];
const SCREENS: [(Context, &[&str]); 5] = [(Context::Bag, &[]), (Context::Mobi, &["mobiglas"]), (Context::Mobi, &["starmap"]), (Context::Mobi, &["contacts"]), (Context::Menu, &[])];

struct Rig {
    m: Mapper,
    t: f64,
    now: Input,
    place: Place,
}

fn rig(context: Context, tags: &[&'static str]) -> Rig {
    let mut r = Rig { m: Mapper::new(map::read(map::OWN).unwrap()), t: 10.0, now: Input { sticks: [128; 4], ..Input::default() }, place: Place { context, tags: tags.to_vec(), ..Place::default() } };
    r.run(0.5);
    r
}

impl Rig {
    fn run(&mut self, secs: f64) -> Vec<Out> {
        (0..(secs / 0.004).round() as usize)
            .map(|_| {
                self.t += 0.004;
                self.m.step(self.t, &self.now, self.place.clone())
            })
            .collect()
    }
    fn hold(&mut self, b: &str, secs: f64) -> Vec<Out> {
        self.now.buttons = b.split('+').filter(|n| !n.is_empty()).fold(0, |a, n| a | bit(n));
        self.now.pull = ["l2", "r2"].map(|n| if self.now.buttons & bit(n) != 0 { 255 } else { 0 });
        self.run(secs)
    }
    fn tap(&mut self, b: &str) -> Vec<Out> {
        let mut all = self.hold(b, 0.1);
        (self.now.buttons, self.now.pull) = (0, [0; 2]);
        all.extend(self.run(0.6));
        all
    }
}

fn key(name: &str) -> map::Key {
    map::key(name).unwrap()
}

fn sends(all: &[Out], name: &str) -> bool {
    all.iter().any(|o| o.keys.contains(&key(name)))
}

/// What counts in a place, the first row of each button and way.
fn rows(context: Context, tags: &[&'static str]) -> Vec<Bind> {
    let r = rig(context, tags);
    let mut out: Vec<Bind> = Vec::new();
    for b in r.m.binds.iter().filter(|b| b.sheet == Sheet::Main && r.m.applies(b)) {
        let way = |h: How| match h { How::Press | How::Tap => 0, How::Hold => 1, _ => 2 };
        if !out.iter().any(|a| a.buttons == b.buttons && way(a.how) == way(b.how)) {
            out.push(b.clone());
        }
    }
    out
}

#[test]
fn a_key_that_means_one_thing_is_on_one_button_everywhere() {
    // The game uses these for something else on foot than in a seat, or in one seat than in another.
    let two_things = ["b", "g", "i", "r", "t", "u", "1", "2", "3", "4", "x", "lctrl", "space", "q", "e", "f", "f4", "esc", "lshift"].map(|n| vec![key(n)]);
    let mut seen: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (context, tags) in PLAY {
        for b in rows(context, tags) {
            let (Act::Keys(k) | Act::TapKey(k) | Act::LongKey(k)) = &b.act else { continue };
            if two_things.contains(k) && !matches!(context, Context::Ship | Context::Car | Context::Turret) || b.act == Act::Nothing {
                continue;
            }
            // Resetting the power is the same press under each of the three.
            if *k == [key("f8")] {
                continue;
            }
            seen.entry(format!("{:?}", b.act)).or_default().insert(format!("{} {:?}", label(b.buttons), b.how), format!("{context:?} {}", b.label));
        }
    }
    let handbrake = format!("{:?}", Act::Keys(vec![key("x")]));
    let split: Vec<_> = seen.iter().filter(|(k, v)| v.len() > 1 && **k != handbrake).collect();
    assert!(seen.len() > 15 && split.is_empty(), "{split:#?}");
}

#[test]
fn the_same_word_is_on_the_same_button() {
    let mut seen: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (context, tags) in PLAY {
        for b in rows(context, tags).into_iter().filter(|b| !b.label.is_empty() && !b.label.starts_with("strafe") && !["increase", "decrease", "max", "reset power", "adjust", "zoom", "gyro", "switch shown state"].contains(&b.label.as_str())) {
            let on = seen.entry(b.label.clone()).or_default();
            on.insert(label(b.buttons), format!("{context:?}"));
        }
    }
    let split: Vec<_> = seen.iter().filter(|(_, v)| v.len() > 1).collect();
    assert!(split.is_empty(), "{split:#?}");
}

#[test]
fn a_vehicle_answers_like_a_ship() {
    for b in ["up", "left", "r3", "square", "r1+up", "r1+triangle", "r1+left", "r1+right", "l1+circle"] {
        let [ship, car] = [(Context::Ship, vec!["flying"]), (Context::Car, vec![])].map(|(c, tags)| {
            let mut r = rig(c, &tags);
            if let Some((first, _)) = b.split_once('+') {
                r.hold(first, 0.3);
            }
            let mut all = r.hold(b, 0.1);
            r.now.buttons = b.split_once('+').map_or(0, |(first, _)| bit(first));
            all.extend(r.run(0.6));
            let keys: std::collections::BTreeSet<String> = all.iter().flat_map(|o| &o.keys).map(|k| format!("{k:?}")).collect();
            (keys, all.iter().map(|o| o.wheel).sum::<i32>())
        });
        assert_eq!(ship, car, "{b}");
        assert!(!ship.0.is_empty() || ship.1 != 0, "{b} does something");
    }
}

#[test]
fn every_screen_clicks_scrolls_and_closes_the_same_way() {
    for (context, tags) in SCREENS {
        let mut r = rig(context, tags);
        assert!(r.tap("cross").iter().any(|o| o.mouse == 1), "{context:?} {tags:?} click");
        assert!(r.tap("square").iter().any(|o| o.mouse == 2), "{context:?} {tags:?} right click");
        assert!(r.hold("r2", 0.3).iter().map(|o| o.wheel).sum::<i32>() > 0, "{context:?} {tags:?} up");
        assert!(r.hold("l2", 0.3).iter().map(|o| o.wheel).sum::<i32>() < 0, "{context:?} {tags:?} down");
        r.tap("l3");
        assert!(r.tap("square").iter().chain(&r.hold("r2", 0.2)).all(|o| o.pad.r2 == 0 && o.pad.l2 == 0), "{context:?} {tags:?}: the game gets no trigger");
    }
    // Locked in the interaction mode: the same, and Circle leaves it.
    for context in [Context::Foot, Context::Eva, Context::Ship, Context::Car] {
        let mut r = rig(context, &[]);
        r.hold("triangle", 3.5);
        r.tap("square");
        assert!(r.m.latched, "{context:?}");
        assert!(r.hold("square", 0.1).iter().any(|o| o.mouse == 2) && r.hold("cross", 0.1).iter().any(|o| o.mouse == 1), "{context:?}");
        let out = r.tap("circle");
        assert!(!r.m.latched && out.iter().all(|o| o.mouse == 0 || o.mouse == 1), "{context:?}");
    }
}

#[test]
fn paddles_and_fn_move_you_and_both_paddles_brake_in_zero_g() {
    for (context, tags) in [(Context::Foot, vec!["weapon"]), (Context::Eva, vec!["weapon"]), (Context::Eva, vec!["hands"])] {
        for (b, k) in [("back-left", "lctrl"), ("back-right", "space"), ("fn-left", "q"), ("fn-right", "e")] {
            assert!(sends(&rig(context, &tags).tap(b), k), "{context:?} {b}");
        }
    }
    // A ship is flown the other way round, on purpose: the hands know it.
    for (b, k) in [("back-left", "q"), ("back-right", "e"), ("fn-left", "lctrl"), ("fn-right", "space")] {
        assert!(sends(&rig(Context::Ship, &["flying"]).tap(b), k), "ship {b}");
    }
    for (context, tags) in [(Context::Eva, vec!["hands"]), (Context::Eva, vec!["tractor"])] {
        let mut r = rig(context, &tags);
        r.hold("back-left", 0.05);
        assert!(sends(&r.hold("back-left+back-right", 0.3), "x"), "{context:?} brakes");
    }
    // With a load on the beam, and while turning it.
    let mut r = rig(Context::Eva, &["tractor"]);
    r.hold("r1", 0.3);
    let all = r.hold("r1+back-left+back-right", 0.3);
    assert!(sends(&all, "x") && all.last().unwrap().mouse == 1, "the beam stays on");
    let mut r = rig(Context::Eva, &["tractor"]);
    r.hold("up", 0.3);
    assert!(sends(&r.hold("up+back-left+back-right", 0.3), "x"));
}

#[test]
fn a_layer_button_and_both_paddles_start_afresh_everywhere() {
    for (context, tags) in PLAY.into_iter().chain(SCREENS) {
        let mut r = rig(context, tags);
        r.hold("r1", 0.3);
        let all = r.hold("r1+back-left+back-right", 0.4);
        assert!(all[2..].iter().all(|o| o.keys.is_empty() && o.mouse == 0), "{context:?} {tags:?} sends nothing");
        assert!(!r.m.latched && r.m.sheet == Sheet::Main && r.m.menu.is_none());
    }
}

#[test]
fn down_the_sights_nothing_puts_the_gun_away_or_drops_them() {
    let mut r = rig(Context::Foot, &["weapon"]);
    r.now.pull = [255, 0];
    r.now.buttons = bit("l2");
    r.run(0.4);
    let mut press = |b: &str, secs: f64| {
        r.now.buttons = bit("l2") | bit(b);
        let mut all = r.run(secs);
        r.now.buttons = bit("l2");
        all.extend(r.run(0.1));
        all
    };
    for (b, long) in [("down", 0.1), ("down", 0.1), ("down", 1.0), ("right", 0.1), ("right", 1.0), ("left", 1.0), ("up", 0.1), ("up", 1.0), ("create", 0.1), ("create", 1.0), ("triangle", 0.1)] {
        let all = press(b, long);
        for k in ["1", "2", "3", "4", "g", "f4"] {
            assert!(!sends(&all, k), "{b} for {long} s sends {k}");
        }
        assert!(all.iter().all(|o| o.pad.l2 == 255 && o.wheel == 0), "{b} for {long} s: the sights stay up");
    }
    assert_eq!(r.m.sheet, Sheet::Main);
}

#[test]
fn opening_power_leaves_the_mining_laser_alone() {
    let mut r = rig(Context::Ship, &["flying", "mining"]);
    let rb = 0x0200;
    assert!(r.hold("r1", 0.8).iter().chain(&r.tap("r1+triangle")).all(|o| o.pad.buttons & rb == 0));
    r.run(1.0);
    r.hold("r1", 0.1);
    r.hold("r1+triangle", 0.1);
    r.hold("r1", 0.05);
    assert!(r.hold("", 0.8).iter().all(|o| o.pad.buttons & rb == 0), "nor does a quick combination touch it");
    assert!(r.tap("r1").iter().any(|o| o.pad.buttons & rb != 0), "a short press is the laser");
}

#[test]
fn r3_is_melee_with_a_weapon_or_empty_hands_and_not_down_the_sights() {
    let rs = |r: &mut Rig, b: &str| r.hold(b, 0.4).iter().any(|o| o.pad.buttons & 0x80 != 0);
    for tags in [&["weapon"], &["melee"], &["hands"]] {
        assert!(rs(&mut rig(Context::Foot, tags), "r3"), "{tags:?}");
    }
    for tags in [&["tractor"], &["medical"], &["tool"], &["item"]] {
        assert!(!rs(&mut rig(Context::Foot, tags), "r3"), "{tags:?}");
    }
    let mut r = rig(Context::Foot, &["weapon"]);
    r.hold("l2", 0.5);
    assert!(!rs(&mut r, "l2+r3"), "aiming");
    // Running first, then the other stick: that is a hit, not the HUD's own sign.
    let mut r = rig(Context::Foot, &["weapon"]);
    r.hold("l3", 0.5);
    assert!(rs(&mut r, "l3+r3") && r.m.asked.is_empty());
}

#[test]
fn all_power_is_both_shoulders_twice_whichever_goes_down_first() {
    // Presses and gaps in milliseconds; the later button follows the earlier one by `lag`.
    let twice = |context, tags: &[&'static str], first: &str, second: &str, lag: f64| {
        let mut r = rig(context, tags);
        let mut all = vec![];
        for _ in 0..2 {
            r.now.buttons = bit(first);
            if lag > 0.0 {
                all.extend(r.run(lag));
            }
            r.now.buttons |= bit(second);
            all.extend(r.run(0.1));
            r.now.buttons = bit(second);
            all.extend(r.run(0.02));
            r.now.buttons = 0;
            all.extend(r.run(0.12));
        }
        all.extend(r.run(1.0));
        let ups = |f: &dyn Fn(&Out) -> bool| all.windows(2).filter(|w| f(&w[1]) && !f(&w[0])).count() + usize::from(f(&all[0]));
        (ups(&|o| o.keys.contains(&key("u"))), ups(&|o| o.mouse & 4 != 0))
    };
    for (context, tags) in [(Context::Ship, &["flying"][..]), (Context::Ship, &["mining"]), (Context::Car, &[])] {
        for (first, second) in [("r1", "l1"), ("l1", "r1")] {
            for lag in [0.0, 0.01, 0.03, 0.05] {
                assert_eq!(twice(context, tags, first, second, lag), (1, 0), "{context:?} {tags:?}, {first} first by {lag}: power once, no submode");
            }
        }
        // R1 as a layer, then L1 twice: power too.
        let mut r = rig(context, tags);
        let mut all = r.hold("r1", 0.4);
        for b in ["r1+l1", "r1", "r1+l1", "r1"] {
            all.extend(r.hold(b, 0.1));
        }
        assert!(sends(&all, "u") && all.iter().all(|o| o.mouse & 4 == 0), "{context:?}");
        // Zoomed in or reaching for the seat, R1 twice is the submode as ever, and never the power.
        let mut r = rig(context, tags);
        let mut all = r.hold("l1", 0.4);
        for b in ["r1+l1", "l1", "r1+l1", "l1"] {
            all.extend(r.hold(b, 0.1));
        }
        all.extend(r.run(1.0));
        assert!(!sends(&all, "u") && all.iter().any(|o| o.mouse & 4 != 0), "{context:?}");
    }
}

#[test]
fn zoomed_in_a_vehicle_you_can_brake_and_fire_at_once() {
    let mut r = rig(Context::Car, &[]);
    r.hold("l1", 0.3);
    let all = r.hold("l1+back-left+back-right", 0.3);
    let last = all.last().unwrap();
    assert!(last.keys.contains(&key("x")) && last.mouse == 1 && last.pad.buttons & 0x100 != 0, "{last:?}");
}

#[test]
fn scanning_has_its_own_buttons_only_when_you_want_it() {
    let scans = |r: &mut Rig| {
        r.hold("r1", 0.4);
        let mut all = r.hold("r1+r3", 0.1);
        all.extend(r.hold("r1", 0.3));
        r.hold("", 0.5);
        sends(&all, "v")
    };
    let mut r = rig(Context::Ship, &["flying"]);
    assert!(!scans(&mut r));
    r.m.binds.extend(map::read(map::SCAN).unwrap());
    assert!(scans(&mut r));
    let mut r = rig(Context::Foot, &["weapon"]);
    r.m.binds.extend(map::read(map::SCAN).unwrap());
    assert!(!scans(&mut r));
}
