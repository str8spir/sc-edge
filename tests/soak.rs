//! Random play for the buttons, and what must hold of the table they work by. The seeds are fixed, so a
//! failure comes back the same way each time.
use sc_edge::buttons::{self, bit, Buttons, NAMES};
use sc_edge::map::{self, key, x, Act, Bind, Context, How, Key, Mapper, Out, Place, Sheet};
use sc_edge::pad::Input;

/// xorshift64*: small, and the same everywhere.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    /// True once in `n`.
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    fn from<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

const CONTEXTS: [Context; 10] = [Context::Safe, Context::Foot, Context::Eva, Context::Menu, Context::Bag, Context::Mobi, Context::Seated, Context::Ship, Context::Turret, Context::Car];

/// The finer points the app gives a situation (context.rs), one at a time.
fn tags(c: Context) -> &'static [&'static [&'static str]] {
    match c {
        Context::Foot | Context::Eva => &[&["hands"], &["weapon"], &["medical"], &["tractor"], &["tool"], &["melee"], &["grenade"], &["pen"], &["item"]],
        Context::Ship => &[&[], &["landed"], &["flying"], &["missiles"], &["scanning"], &["mining"], &["salvage"]],
        _ => &[&[]],
    }
}

fn vehicle(c: Context) -> bool {
    matches!(c, Context::Ship | Context::Turret | Context::Car | Context::Seated)
}

fn table() -> Vec<Bind> {
    map::read(map::OWN).unwrap()
}

struct Play {
    m: Mapper,
    t: f64,
    input: Input,
    place: Place,
    out: Out,
    /// Since when each key has been down.
    since: Vec<(Key, f64)>,
    /// What may go down while mobiGlas covers a vehicle.
    in_mobi: Vec<Key>,
    seed: u64,
}

impl Play {
    fn new(context: Context, seed: u64) -> Self {
        let binds = table();
        let mobi = |tags: Vec<&'static str>| Place { context: Context::Mobi, tags, ..Place::default() };
        let covers = [mobi(vec![]), mobi(vec!["starmap"]), mobi(vec!["contacts"])];
        let mut in_mobi: Vec<Key> = ["esc", "enter"].iter().map(|k| key(k).unwrap()).collect();
        for b in binds.iter().filter(|b| b.sheet != Sheet::Main || b.game == "player/mobiglas" || covers.iter().any(|p| p.is(&b.places))) {
            if let Act::Keys(k) | Act::Screen(k) | Act::TapKey(k) | Act::LongKey(k) = &b.act {
                in_mobi.extend(k);
            }
        }
        // The camera's own two.
        in_mobi.extend([key("f4").unwrap(), key("z").unwrap()]);
        let place = Place { context, tags: tags(context)[0].to_vec(), vr: seed % 2 == 1, ..Place::default() };
        Play { m: Mapper::new(binds), t: 10.0, input: Input::default(), place, out: Out::default(), since: Vec::new(), in_mobi, seed }
    }

    fn at(&self) -> String {
        format!("seed {}, {:.3} s, {:?} {:?} {:?}, down: {}", self.seed, self.t, self.place.context, self.place.tags, self.m.sheet, buttons::label(self.input.buttons))
    }

    fn step(&mut self, dt: f64) {
        self.t += dt;
        let out = self.m.step(self.t, &self.input, self.place.clone());
        let (t, at) = (self.t, self.at());
        // Held Backspace kills the character: from the buttons it never goes out at all.
        assert!(!out.keys.contains(&key("backspace").unwrap()), "Backspace: {at}");
        self.since.retain(|(k, since)| {
            let down = out.keys.contains(k);
            // Shorter than the game looks, and the press would be lost.
            assert!(down || t - since >= 0.0079, "{k:x?} was down for {:.1} ms only: {at}", (t - since) * 1000.0);
            down
        });
        let new: Vec<Key> = out.keys.iter().copied().filter(|k| !self.out.keys.contains(k)).collect();
        self.since.extend(new.iter().map(|k| (*k, t)));
        if self.m.frozen() {
            assert!(new.iter().all(|k| self.in_mobi.contains(k)), "{new:x?} with mobiGlas over a vehicle: {at}");
            assert_eq!((out.pad.l2, out.pad.r2, out.pad.sticks), (0, 0, [0; 4]), "with mobiGlas over a vehicle: {at}");
            assert_eq!(out.pad.buttons & !self.out.pad.buttons, 0, "a pad button with mobiGlas over a vehicle: {at}");
        }
        self.out = out;
    }

    /// Everything let go, and three seconds gone by.
    fn let_go(&mut self) {
        self.input = Input::default();
        for _ in 0..375 {
            self.step(0.008);
        }
    }

    fn tap(&mut self, b: &str) {
        self.input.buttons = b.split('+').fold(0, |a, n| a | bit(n));
        for _ in 0..13 {
            self.step(0.008);
        }
        self.input.buttons = 0;
        for _ in 0..90 {
            self.step(0.008);
        }
    }

    /// Nothing may be down now but what a panel left open keeps down, and both paddles close those.
    fn all_up(&mut self) {
        if self.m.off {
            self.input.buttons = bit("create") | bit("options");
            for _ in 0..140 {
                self.step(0.008);
            }
            self.let_go();
            assert!(!self.m.off, "the off switch does not switch back: {}", self.at());
        }
        if self.m.menu.is_some() {
            self.tap("circle");
            assert!(self.m.menu.is_none(), "the pad's menu does not close: {}", self.at());
        }
        let theirs = matches!(self.m.place().context, Context::Bag | Context::Menu | Context::Mobi);
        let open = if self.m.latched || self.m.sheet == Sheet::AdvCam { self.out.keys.len() } else { 0 };
        assert!(self.out.keys.len() == open && self.out.mouse == 0 && self.out.pad.buttons == 0, "still down: {:?}, {}", self.out, self.at());
        // A stick at rest reads 127 of 255, a hair off the middle.
        assert!((self.out.pad.l2, self.out.pad.r2) == (0, 0) && self.out.pad.sticks.iter().all(|s| s.abs() < 300), "still pushed: {:?}, {}", self.out.pad, self.at());
        assert!(matches!(self.m.sheet, Sheet::Main | Sheet::AdvCam), "a held layer outlasts its button: {}", self.at());
        // The way back.
        for _ in 0..4 {
            if self.m.panel_open() {
                self.tap("back-left+back-right");
            }
        }
        assert!(theirs || !self.m.panel_open(), "no way back: {}", self.at());
        assert_eq!((self.m.sheet, self.m.latched), (Sheet::Main, false), "no way back: {}", self.at());
        assert!(self.out.keys.is_empty() && self.out.mouse == 0 && self.out.pad.buttons == 0, "down after the way back: {:?}, {}", self.out, self.at());
    }
}

/// A few minutes in one situation and from it into others, with everything pressed at random.
fn soak(context: Context, seed: u64, rounds: usize) {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut p = Play::new(context, seed);
    let layers = ["l1", "r1", "mute", "create", "triangle", "up", "ps", "back-left", "back-right", "l3", "r3"].map(bit);
    for _ in 0..rounds {
        // Twenty seconds of play.
        let until = p.t + 20.0;
        let home = p.place.clone();
        while p.t < until {
            if d.one_in(12) {
                // Up to about four at once, the layer buttons more often.
                let b = if d.one_in(3) { d.from(&layers) } else { 1 << d.below(23) };
                p.input.buttons ^= b;
            }
            if d.one_in(40) || p.input.buttons.count_ones() > 4 {
                p.input.buttons &= d.next() as u32 & d.next() as u32;
            }
            if d.one_in(25) {
                p.input.pull[d.below(2)] = d.from(&[0, 0, 0, 20, 40, 60, 130, 200, 255]);
            }
            for (n, b) in ["l2", "r2"].iter().enumerate() {
                p.input.buttons = p.input.buttons & !bit(b) | if p.input.pull[n] > 0 { bit(b) } else { 0 };
            }
            if d.one_in(30) {
                p.input.sticks[d.below(4)] = d.from(&[128, 128, 128, 0, 90, 200, 255]);
            }
            if d.one_in(30) {
                p.input.touch = (!d.one_in(3)).then(|| (d.below(3) as u8, d.below(1920) as u16, d.below(1080) as u16));
            }
            // The game changes its mind under all that: mostly the finer points, now and then the place.
            if d.one_in(250) {
                p.place.tags = d.from(tags(p.place.context)).to_vec();
                p.place.r2_point = d.from(&[None, Some(90), Some(180)]);
            }
            if d.one_in(500) {
                let c = d.from(&CONTEXTS);
                p.place = if d.one_in(2) { home.clone() } else { Place { context: c, tags: d.from(tags(c)).to_vec(), ..Place::default() } };
            }
            // The loop comes round after 4 ms, or a little later; a press lasts two turns at least.
            let dt = d.from(&[0.004, 0.004, 0.005, 0.008, 0.012]);
            p.step(dt);
            p.step(dt);
        }
        p.let_go();
        p.all_up();
        p.place = home;
        p.let_go();
        p.all_up();
    }
}

#[test]
fn random_play_on_foot_leaves_nothing_down() {
    for (n, c) in [Context::Foot, Context::Eva, Context::Safe].into_iter().enumerate() {
        for seed in 0..4 {
            soak(c, 1 + seed + 10 * n as u64, 9);
        }
    }
}

#[test]
fn random_play_in_vehicles_leaves_nothing_down() {
    for (n, c) in [Context::Ship, Context::Car, Context::Turret, Context::Seated].into_iter().enumerate() {
        for seed in 0..4 {
            soak(c, 101 + seed + 10 * n as u64, 9);
        }
    }
}

#[test]
fn random_play_on_screens_leaves_nothing_down() {
    for (n, c) in [Context::Menu, Context::Bag, Context::Mobi].into_iter().enumerate() {
        for seed in 0..4 {
            soak(c, 201 + seed + 10 * n as u64, 9);
        }
    }
}

/// Every key, mouse and pad button that goes down, step by step, while `hand` works the buttons.
fn presses(place: &Place, hand: &[(f64, &str, bool)], secs: f64) -> Vec<(usize, String)> {
    let mut p = Play::new(place.context, 0);
    p.place = place.clone();
    for _ in 0..30 {
        p.step(0.008);
    }
    let (start, mut seen) = (p.t, Vec::new());
    for n in 0..(secs / 0.008) as usize {
        for (at, b, down) in hand {
            if p.t - start >= *at && p.t - start - 0.008 < *at {
                p.input.buttons = if *down { p.input.buttons | bit(b) } else { p.input.buttons & !bit(b) };
            }
        }
        let was = p.out.clone();
        p.step(0.008);
        let mut new: Vec<String> = p.out.keys.iter().filter(|k| !was.keys.contains(k)).map(|k| format!("key {k:x?}")).collect();
        new.extend((p.out.mouse & !was.mouse != 0).then(|| format!("mouse {}", p.out.mouse & !was.mouse)));
        new.extend((p.out.pad.buttons & !was.pad.buttons != 0).then(|| format!("pad {:x}", p.out.pad.buttons & !was.pad.buttons)));
        new.extend((p.out.wheel != 0).then(|| "wheel".to_owned()));
        if !new.is_empty() {
            seen.push((n, new.join(" + ")));
        }
    }
    seen
}

/// A button pressed once with a layer's button held does one thing, whichever of the two is let go first.
#[test]
fn one_press_in_a_layer_is_one_action() {
    let mut bad = Vec::new();
    for c in CONTEXTS {
        for t in tags(c) {
            let place = Place { context: c, tags: t.to_vec(), ..Place::default() };
            for layer in ["l1", "r1", "mute", "create", "up"] {
                // Those that are no layer here, or the same one whatever is in the hand.
                if layer == "r1" && c != Context::Ship || layer == "up" && !t.contains(&"tractor") || ["mute", "create"].contains(&layer) && *t != tags(c)[0] {
                    continue;
                }
                for (press, up, layer_up) in [(0.30, 0.40, 0.90), (0.30, 1.10, 1.50), (0.30, 0.60, 0.45), (0.30, 1.60, 0.36), (0.30, 1.60, 1.10)] {
                    let alone = presses(&place, &[(0.0, layer, true), (layer_up, layer, false)], 2.2);
                    for (b, _) in &NAMES[..23] {
                        // The triggers are not buttons, and PS and the paddles work the panels themselves.
                        if *b == layer || ["l2", "r2", "ps", "l1", "r1", "mute", "create"].contains(b) {
                            continue;
                        }
                        let both = presses(&place, &[(0.0, layer, true), (press, b, true), (up, b, false), (layer_up, layer, false)], 2.2);
                        // What the layer's own button does by itself does not count.
                        let mut own: Vec<&String> = alone.iter().map(|a| &a.1).collect();
                        let more: Vec<&(usize, String)> = both.iter().filter(|(_, w)| match own.iter().position(|o| *o == w) {
                            Some(i) => {
                                own.remove(i);
                                false
                            }
                            None => true,
                        }).collect();
                        let quick = more.iter().any(|(_, w)| w.contains("2a, false"));
                        // Shift before its click is one action in two steps; a wheel turns for as long as it is held.
                        if more.iter().filter(|(_, w)| w != "wheel").count() > 1 + usize::from(quick) {
                            bad.push(format!("{c:?} {t:?}: {layer} held 0 to {layer_up}, {b} {press} to {up}: {more:?}"));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} of them:\n{}", bad.len(), bad.join("\n"));
}

/// Both stick clicks at once are the HUD's, wherever and whatever else is held: the game gets nothing of them,
/// and what was down stays down.
#[test]
fn both_stick_clicks_are_only_the_huds_everywhere() {
    for place in places() {
        for with in ["", "l2", "l1", "r1", "create", "mute", "triangle", "fn-left", "back-left"] {
            for (gap, long) in [(0, 2), (6, 5), (10, 60)] {
                let play = |sticks: bool| {
                    let mut p = Play::new(place.context, 0);
                    p.place = Place { tags: place.tags.iter().copied().filter(|t| *t != "aiming").collect(), ..place.clone() };
                    let held = if with.is_empty() { 0 } else { bit(with) } | if place.tags.contains(&"aiming") { bit("l2") } else { 0 };
                    let mut sent = Vec::new();
                    for n in 0..230 {
                        // Two seconds in, one stick, a little later the other; then both up, one after the other.
                        let down = |from: usize, to: usize| sticks && (from..to).contains(&n);
                        p.input.buttons = held | if down(100, 101 + gap + long) { bit("l3") } else { 0 } | if down(100 + gap, 103 + gap + long) { bit("r3") } else { 0 };
                        p.input.pull[0] = if held & bit("l2") != 0 { 255 } else { 0 };
                        p.step(0.008);
                        sent.push((p.out.clone(), p.m.sheet));
                    }
                    (sent, p.m.asked)
                };
                let (without, none) = play(false);
                let (sent, asked) = play(true);
                assert!(none.is_empty());
                assert_eq!(asked, ["hud"], "{place:?} with {with:?}, {gap} {long}");
                let first = sent.iter().zip(&without).position(|(a, b)| a != b);
                assert_eq!(first, None, "{place:?} with {with:?}, {gap} {long}: {:?}", first.map(|n| (&sent[n], &without[n])));
            }
        }
    }
}

// ---- the table ----

/// Every situation the app can make of the game's data, with the sights up where a gun is out.
fn places() -> Vec<Place> {
    let mut all = Vec::new();
    for c in CONTEXTS {
        for t in tags(c) {
            all.push(Place { context: c, tags: t.to_vec(), ..Place::default() });
        }
        all.push(Place { context: c, ..Place::default() });
        all.push(Place { context: c, vr: true, ..Place::default() });
    }
    for c in [Context::Foot, Context::Eva] {
        all.push(Place { context: c, tags: vec!["weapon", "aiming"], ..Place::default() });
    }
    for t in ["starmap", "contacts"] {
        all.push(Place { context: Context::Mobi, tags: vec![t], ..Place::default() });
    }
    all
}

/// The ways of pressing that stand in each other's way.
fn way(h: How) -> u8 {
    match h {
        How::Press | How::Tap => 0,
        How::Hold => 1,
        How::Double | How::DoubleAlso => 2,
    }
}

fn row(b: &Bind) -> String {
    format!("{} {:?} in {:?}, {:?}: \"{}\" {:?}", buttons::label(b.buttons), b.how, b.places, b.sheet, b.label, b.act)
}

/// The rows a place has, taken by the app's own rule.
fn at(p: &Place) -> Mapper {
    let mut m = Mapper::new(table());
    let pull = if p.tags.contains(&"aiming") { [255, 0] } else { [0, 0] };
    let sent = Place { tags: p.tags.iter().copied().filter(|t| *t != "aiming").collect(), ..p.clone() };
    m.step(1.0, &Input { pull, ..Input::default() }, sent.clone());
    m.step(1.1, &Input { pull, ..Input::default() }, sent);
    m
}

#[test]
fn every_row_of_the_table_can_be_reached() {
    let binds = table();
    let mut reached = vec![false; binds.len()];
    for p in places() {
        let m = at(&p);
        assert_eq!(m.place().tags, p.tags, "the place taken up");
        for (i, b) in binds.iter().enumerate().filter(|(_, b)| m.applies(b)) {
            let shadowed = binds[..i].iter().any(|a| a.buttons == b.buttons && a.sheet == b.sheet && way(a.how) == way(b.how) && m.applies(a));
            reached[i] |= !shadowed;
        }
    }
    let lost: Vec<String> = binds.iter().zip(&reached).filter(|(_, r)| !**r).map(|(b, _)| row(b)).collect();
    assert!(lost.is_empty(), "{} rows nobody can reach:\n{}", lost.len(), lost.join("\n"));
}

/// Presses a row the way it says, in a place where it is the one that counts, and tells whether it did its thing.
fn works(b: &Bind, place: &Place) -> bool {
    let sent = Place { tags: place.tags.iter().copied().filter(|t| *t != "aiming").collect(), ..place.clone() };
    let mut p = Play::new(sent.context, 0);
    p.place = sent;
    let l2 = place.tags.contains(&"aiming");
    let run = |p: &mut Play, buttons: Buttons, secs: f64, seen: &mut dyn FnMut(&Play)| {
        p.input.buttons = buttons | if l2 { bit("l2") } else { 0 };
        p.input.pull = ["l2", "r2"].map(|n| if p.input.buttons & bit(n) != 0 { 255 } else { 0 });
        for _ in 0..(secs / 0.008) as usize {
            p.step(0.008);
            seen(p);
        }
    };
    let mut none = |_: &Play| {};
    run(&mut p, 0, 0.5, &mut none);
    // Its layer first: held open, or a panel that stays.
    let mut base = 0;
    if b.sheet == Sheet::AdvCam {
        p.m.sheet = Sheet::AdvCam;
        run(&mut p, 0, 0.6, &mut none);
    } else if b.sheet != Sheet::Main {
        let Some(open) = p.m.binds.iter().find(|o| o.act == Act::Layer(b.sheet) && o.sheet == Sheet::Main && p.m.applies(o)).cloned() else { return false };
        base = open.buttons;
        run(&mut p, base, 1.2, &mut none);
        if p.m.sheet != b.sheet {
            return false;
        }
    }
    let mut done = false;
    let mut see = |p: &Play| {
        done |= match &b.act {
            Act::Keys(k) | Act::Screen(k) | Act::LongKey(k) | Act::TapKey(k) => k.iter().all(|k| p.out.keys.contains(k)),
            Act::Pad(m) => p.out.pad.buttons & m == *m,
            Act::Mouse(m) => p.out.mouse & m == *m,
            Act::Wheel(w) => p.out.wheel.signum() == w.signum(),
            Act::Layer(s) => p.m.sheet == *s,
            // What else there is shows nowhere in what goes out, or does nothing on purpose.
            _ => true,
        }
    };
    let last = 1 << b.last;
    let first = base | b.buttons & !last;
    if first != base {
        run(&mut p, first, 0.02, &mut see);
    }
    match b.how {
        How::Press | How::Tap => run(&mut p, first | last, 0.2, &mut see),
        How::Hold => run(&mut p, first | last, 1.2, &mut see),
        How::Double | How::DoubleAlso => {
            run(&mut p, first | last, 0.08, &mut see);
            run(&mut p, first, 0.08, &mut see);
            run(&mut p, first | last, 0.15, &mut see);
        }
    }
    run(&mut p, base, 0.6, &mut see);
    done
}

#[test]
fn every_row_does_its_thing_when_it_is_pressed() {
    let binds = table();
    // The check itself: a row that says one key and sends another is found out.
    let mut other = binds.iter().find(|b| b.sheet == Sheet::Main && b.how == How::Press && matches!(b.act, Act::Keys(_))).unwrap().clone();
    let there = places().into_iter().find(|p| at(p).applies(&other)).unwrap();
    other.act = Act::Keys(vec![key("f12").unwrap()]);
    assert!(!works(&other, &there));

    let mut lost = Vec::new();
    for (i, b) in binds.iter().enumerate() {
        let mine = |p: &Place| {
            let m = at(p);
            m.applies(b) && !binds[..i].iter().any(|a| a.buttons == b.buttons && a.sheet == b.sheet && way(a.how) == way(b.how) && m.applies(a))
        };
        if !places().iter().filter(|p| mine(p)).any(|p| works(b, p)) {
            lost.push(row(b));
        }
    }
    assert!(lost.is_empty(), "{} rows do nothing when pressed:\n{}", lost.len(), lost.join("\n"));
}

#[test]
fn no_two_rows_are_the_same_press_in_the_same_place() {
    let binds = table();
    let mut double = Vec::new();
    for (i, b) in binds.iter().enumerate() {
        for a in &binds[..i] {
            // One naming the place and one for everywhere is a special case; two naming it are a slip.
            let same_place = a.places.is_empty() && b.places.is_empty() || a.places.iter().any(|p| b.places.contains(p));
            if a.buttons == b.buttons && a.sheet == b.sheet && way(a.how) == way(b.how) && same_place {
                double.push(format!("{}\n    after {}", row(b), row(a)));
            }
        }
    }
    assert!(double.is_empty(), "{} double rows:\n{}", double.len(), double.join("\n"));
}

/// The key names are checked as the table is read; here, that no row sends what must never be held.
#[test]
fn no_row_sends_backspace_and_every_row_does_something_it_says() {
    let never = key("backspace").unwrap();
    for b in table() {
        if let Act::Keys(k) | Act::Screen(k) | Act::LongKey(k) | Act::TapKey(k) = &b.act {
            assert!(!k.is_empty() && !k.contains(&never), "{}", row(&b));
        }
        assert!(b.act != Act::Pad(x::GUIDE), "{}", row(&b));
    }
    assert!(map::read("[[bind]]\nb = \"cross\"\ndo = \"key:nokey\"").is_err(), "a key nobody knows is told");
    assert!(sc_edge::menu::SHIP.iter().all(|r| r.act.strip_prefix("key:").is_none_or(|k| k.split('+').all(|k| key(k).is_some()))), "the ship menu's keys");
}

/// On the smallest tile a label shrinks to 11.5 units before it is cut short.
#[test]
fn labels_fit_their_tile() {
    let font = fontdue::Font::from_bytes(include_bytes!("../fonts/Inter-Bold.otf").as_slice(), fontdue::FontSettings::default()).unwrap();
    let wide = |t: &str| t.chars().map(|c| font.metrics(c, 11.5).advance_width).sum::<f32>();
    let clusters = ["up", "down", "left", "right", "cross", "circle", "square", "triangle"].iter().fold(0, |a, n| a | bit(n));
    let mut long = Vec::new();
    for b in table() {
        let face = buttons::each(b.buttons & clusters).count() == 1;
        for part in b.label.split(" / ") {
            let part = part.trim_start_matches("hold: ").trim_start_matches("2x: ").trim_start_matches("press: ");
            // A tile beside the D-pad or the face buttons has 124 units for its words, a chip has a line.
            if face && wide(part) > 124.0 || part.chars().count() > 34 {
                long.push(format!("\"{part}\" is {:.0} wide: {}", wide(part), row(&b)));
            }
        }
    }
    assert!(long.is_empty(), "{} labels too long:\n{}", long.len(), long.join("\n"));
}

#[test]
fn vehicles_are_the_ones_with_a_seat() {
    // So that a new situation is not forgotten in the random play.
    for c in CONTEXTS {
        assert_eq!(vehicle(c), ["ship", "turret", "car", "seated"].contains(&c.tag()));
    }
}
