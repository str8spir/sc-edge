//! What every button really sends, tried out on the button table itself: cargo run --example table
//! One line for each situation, held button, button and way of pressing: tab separated.
use sc_edge::buttons::{bit, NAMES};
use sc_edge::map::{self, Context, Mapper, Out, Place, Sheet};
use sc_edge::pad::Input;

const PLACES: [(&str, Context, &[&str], bool); 19] = [
    ("empty hands", Context::Foot, &["hands"], false),
    ("gun", Context::Foot, &["weapon"], false),
    ("gun, aiming", Context::Foot, &["weapon"], true),
    ("item", Context::Foot, &["item"], false),
    ("med gun", Context::Foot, &["medical"], false),
    ("tractor", Context::Foot, &["tractor"], false),
    ("tool", Context::Foot, &["tool"], false),
    ("zero-g, hands", Context::Eva, &["hands"], false),
    ("zero-g, gun", Context::Eva, &["weapon"], false),
    ("ship", Context::Ship, &["flying"], false),
    ("ship, missiles", Context::Ship, &["flying", "missiles"], false),
    ("ship, scanning", Context::Ship, &["flying", "scanning"], false),
    ("ship, mining", Context::Ship, &["flying", "mining"], false),
    ("vehicle", Context::Car, &[], false),
    ("turret", Context::Turret, &[], false),
    ("mobiglas", Context::Mobi, &["mobiglas"], false),
    ("star map", Context::Mobi, &["starmap"], false),
    ("inventory", Context::Bag, &[], false),
    ("game menu", Context::Menu, &[], false),
];

const KEYS: &str = "1 2 3 4 5 6 7 8 9 0 q w e r t y u i o p a s d f g h j k l z x c v b n m f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12 tab esc space enter lalt ralt lctrl rctrl lshift rshift slash lbracket rbracket nummul numplus numminus num0 num1 num2 num3 num4 uparrow downarrow leftarrow rightarrow home end pgup pgdn backspace minus equals comma period printscreen";

fn say(all: &[Out], m: &mut Mapper, before: Sheet) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut add = |s: String| if !seen.contains(&s) { seen.push(s) };
    let pad = ["up", "down", "left", "right", "start", "back", "ls", "rs", "lb", "rb", "guide", "", "a", "b", "x", "y"];
    for o in all {
        if !o.keys.is_empty() {
            let names: Vec<&str> = o.keys.iter().map(|k| KEYS.split(' ').find(|n| map::key(n) == Some(*k)).unwrap_or("?")).collect();
            add(format!("key {}", names.join("+")));
        }
        for (n, name) in pad.iter().enumerate().filter(|(n, _)| o.pad.buttons & (1 << n) != 0) {
            let _ = n;
            add(format!("pad {name}"));
        }
        if o.pad.l2 > 0 { add("pad LT".into()); }
        if o.pad.r2 > 0 { add("pad RT".into()); }
        for (b, name) in [(1, "left"), (2, "right"), (4, "middle")] {
            if o.mouse & b != 0 { add(format!("mouse {name}")); }
        }
        if o.wheel != 0 { add(format!("wheel {}", if o.wheel > 0 { "up" } else { "down" })); }
    }
    for a in m.asked.drain(..) { add(format!("app {a}")); }
    if m.sheet != before { add(format!("layer {:?}", m.sheet)); }
    if m.menu.is_some() { add("menu".into()); }
    seen.join(", ")
}

/// The rows of the table that a button has here, most buttons first.
fn rows<'a>(m: &'a Mapper, button: &str, held: u32, sheet: Sheet) -> Vec<&'a map::Bind> {
    let b = bit(button);
    let fits = |r: &&map::Bind| r.sheet == sheet && r.buttons & b != 0 && (held | b) & r.buttons == r.buttons && m.applies(r);
    let best = m.binds.iter().filter(fits).map(|r| r.buttons.count_ones()).max().unwrap_or(0);
    let mut out: Vec<&map::Bind> = Vec::new();
    for r in m.binds.iter().filter(fits).filter(|r| r.buttons.count_ones() == best) {
        if !out.iter().any(|o| o.how == r.how) { out.push(r); }
    }
    out
}

fn main() {
    for (name, context, tags, aim) in PLACES {
        for hold in ["", "l1", "r1", "mute", "create"] {
            for (button, _) in NAMES {
                if button == hold || button.starts_with("ls-") || button.starts_with("rs-") || aim && button == "l2" { continue; }
                for way in ["tap", "hold", "x2"] {
                    let mut m = Mapper::new(map::read(map::OWN).unwrap());
                    let place = Place { context, tags: tags.to_vec(), ..Place::default() };
                    let mut t = 10.0;
                    let mut input = Input { sticks: [128; 4], ..Input::default() };
                    let mut run = |m: &mut Mapper, input: &Input, secs: f64| -> Vec<Out> {
                        (0..(secs / 0.004) as usize).map(|_| { t += 0.004; m.step(t, input, place.clone()) }).collect()
                    };
                    let set = |input: &mut Input, b: u32| {
                        input.buttons = b | if aim { bit("l2") } else { 0 };
                        input.pull = [if input.buttons & bit("l2") != 0 { 255 } else { 0 }, if b & bit("r2") != 0 { 255 } else { 0 }];
                    };
                    set(&mut input, 0);
                    run(&mut m, &input, 0.5);
                    let mut base = 0;
                    if hold == "create" {
                        set(&mut input, bit("create"));
                        run(&mut m, &input, 0.8);
                        set(&mut input, 0);
                    } else if !hold.is_empty() {
                        base = bit(hold);
                        set(&mut input, base);
                    }
                    let idle = run(&mut m, &input, 0.8);
                    let now = m.sheet;
                    let kept = say(&idle[idle.len() - 3..], &mut m, now);
                    let before = m.sheet;
                    let mut all = Vec::new();
                    for _ in 0..if way == "x2" { 2 } else { 1 } {
                        set(&mut input, base | bit(button));
                        all.extend(run(&mut m, &input, if way == "hold" { 1.0 } else { 0.08 }));
                        set(&mut input, base);
                        all.extend(run(&mut m, &input, 0.1));
                    }
                    all.extend(run(&mut m, &input, 0.9));
                    let label: Vec<String> = rows(&m, button, base, before).iter().map(|b| format!("{}{}", b.label, match b.how { map::How::Hold => " (hold)", map::How::Double | map::How::DoubleAlso => " (x2)", _ => "" })).collect();
                    let did = say(&all, &mut m, before).split(", ").filter(|s| !kept.split(", ").any(|k| k == *s)).collect::<Vec<_>>().join(", ");
                    println!("{name}\t{hold}\t{button}\t{way}\t{did}\t{}", label.join(" / "));
                }
            }
        }
    }
}
