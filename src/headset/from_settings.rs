//! The headset's options from the settings window (pages/vr.toml, parts contract v1).

use super::{stage::Boxes, visor::{Set, Spot, SPOTS}, Headset, Options};
use crate::draw::{visor::Lines, Picture};
use crate::settings::Settings;
use toml::Value;

/// The visor as the page has it.
pub fn visor(s: &Settings) -> Set {
    let n = |id: &str| s.number(id) as f32;
    Set {
        on: s.flag("vr.visor"),
        wide: n("vr.visor_wide"),
        tall: n("vr.visor_tall"),
        curve: n("vr.visor_curve") / 100.0,
        up: n("vr.visor_up"),
        side: n("vr.visor_side"),
        far: n("vr.visor_far"),
        size: n("vr.visor_size") / 100.0,
        near: [n("vr.visor_sides") / 100.0, n("vr.visor_ends") / 100.0],
        plain: s.text("vr.visor_without") == "plain",
        rim: s.flag("vr.visor_rim"),
        lines: Lines::named(&s.text("vr.visor_lines")),
        spots: std::array::from_fn(|i| {
            let n = |key: &str| s.row_number("vr.part", SPOTS[i].0, key) as f32;
            Spot { across: n("across"), up: n("up"), size: n("size") / 100.0, on: s.row_flag("vr.part", SPOTS[i].0, "on") }
        }),
    }
    .sane()
}

/// What a set-up visor has in place of `old`, as the page keeps it.
fn changes(old: &Set, new: &Set) -> Vec<(Option<&'static str>, &'static str, Value)> {
    let whole = |v: f32| Value::from(v.round() as i64);
    let much = |v: f32| whole(v * 100.0);
    let mut all = Vec::new();
    let mut put = |row, key, a: Value, b: Value| {
        if a != b {
            all.push((row, key, b));
        }
    };
    let far = |v: f32| Value::from((f64::from(v) * 100.0).round() / 100.0);
    for (key, of) in [("visor_wide", (|s| s.wide) as fn(&Set) -> f32), ("visor_tall", |s| s.tall), ("visor_up", |s| s.up), ("visor_side", |s| s.side)] {
        put(None, key, whole(of(old)), whole(of(new)));
    }
    for (key, of) in [("visor_curve", (|s| s.curve) as fn(&Set) -> f32), ("visor_size", |s| s.size), ("visor_sides", |s| s.near[0]), ("visor_ends", |s| s.near[1])] {
        put(None, key, much(of(old)), much(of(new)));
    }
    put(None, "visor_far", far(old.far), far(new.far));
    put(None, "visor_rim", old.rim.into(), new.rim.into());
    put(None, "visor_lines", old.lines.name().into(), new.lines.name().into());
    for (n, (name, _)) in SPOTS.iter().enumerate() {
        let (a, b) = (&old.spots[n], &new.spots[n]);
        put(Some(*name), "across", whole(a.across), whole(b.across));
        put(Some(*name), "up", whole(a.up), whole(b.up));
        put(Some(*name), "size", much(a.size), much(b.size));
        put(Some(*name), "on", a.on.into(), b.on.into());
    }
    all
}

/// Saves what the sticks changed.
pub fn save(s: &Settings, new: &Set) -> Result<(), String> {
    for (row, key, value) in changes(&visor(s), new) {
        s.set("vr", key, row.map(|r| ("part", r)), Some(value))?;
    }
    Ok(())
}

/// Up to 0.30 the visor's height went by its width, and it stood as far away as the ordinary HUD. One set up then keeps
/// its shape. What is on it no longer shrinks with the width, which made it hard to read.
fn bring_over(s: &Settings) {
    if !s.changed("vr", "visor") || ["visor_tall", "visor_far"].iter().any(|k| s.changed("vr", k)) {
        return;
    }
    let wide = s.number("vr.visor_wide");
    let keep = |key: &str, v: Value| s.set("vr", key, None, Some(v));
    let _ = keep("visor_tall", ((wide * 9.0 / 16.0).round() as i64).into())
        .and_then(|()| keep("visor_far", s.number("vr.distance").into()));
}

fn options(s: &Settings, off_in_toml: bool) -> Options {
    Options {
        steamvr: s.flag("vr.steamvr") && !off_in_toml,
        kneeboard: s.flag("vr.kneeboard"),
        port: s.text("vr.port").trim().parse().unwrap_or(Options::default().port),
        distance: s.number("vr.distance") as f32,
        below: s.number("vr.below") as f32,
        width: s.number("vr.width") as f32,
        visor: visor(s),
    }
}

/// Keeps the headset and the settings page in step. Call it from the main loop.
#[derive(Default)]
pub struct Link {
    seen: Option<u64>,
    told: (String, String, bool),
}

impl Link {
    /// Hands the window the older values from sc-edge.toml, which count until you move a slider.
    pub fn new(s: &Settings, c: &crate::config::Config) -> Self {
        for (name, v) in [("vr_distance", c.vr_distance), ("vr_below", c.vr_below), ("vr_width", c.vr_width)] {
            s.set_base(name, f64::from(v));
        }
        bring_over(s);
        Link::default()
    }

    /// True if the page asks to set the visor up with the pad.
    pub fn step(&mut self, headset: &Headset, s: &Settings, off_in_toml: bool, sample: impl Fn() -> Picture, visor: impl Fn() -> Boxes) -> bool {
        let mut ask = false;
        if self.seen != Some(s.revision()) {
            self.seen = Some(s.revision());
            headset.options(options(s, off_in_toml));
        }
        for c in s.commands("vr") {
            if c.name == "test" {
                headset.test(sample(), 10);
            }
            ask |= c.name == "visor-edit";
            // As if the helmet were put on, and taken off again.
            if c.name == "visor" {
                headset.sample(visor(), 12);
            }
        }
        let seen = headset.seen();
        let now = {
            let h = headset.lock();
            (h.steamvr_state.clone(), h.kneeboard_state.clone(), seen)
        };
        if now != self.told {
            let parts: Vec<_> = SPOTS.iter().map(|(id, name)| serde_json::json!({ "id": id, "name": name })).collect();
            s.publish("vr", serde_json::json!({ "steamvr": now.0, "openkneeboard": now.1, "seen": now.2, "parts": parts }));
            self.told = now;
        }
        ask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(folder: &std::path::Path) -> Settings {
        Settings::open(&[("vr".to_owned(), include_str!("../../pages/vr.toml").to_owned())], folder, |e| panic!("{e}"))
    }

    #[test]
    fn what_the_sticks_did_comes_back_from_the_page() {
        let folder = std::env::temp_dir().join(format!("sc-edge-visor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let s = page(&folder);
        assert_eq!(visor(&s), Set::default(), "the page's defaults are the visor's own");
        let mut new = Set { wide: 80.0, tall: 61.0, side: 4.0, up: -7.0, far: 1.35, size: 1.2, near: [0.25, 0.1], curve: 0.66, lines: Lines::Arcs, rim: false, ..Set::default() };
        new.spots[2] = Spot { across: -9.0, up: 3.0, size: 1.4, on: true };
        new.spots[6].on = false;
        save(&s, &new).unwrap();
        let near = |a: Set, b: Set| changes(&a, &b).is_empty();
        assert!(near(visor(&s), new), "{:?}", visor(&s));
        assert!(near(visor(&page(&folder)), new), "and after a new start");
        // Back to where it was: nothing of it stays behind.
        save(&s, &Set::default()).unwrap();
        assert_eq!(visor(&s), Set::default());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_visor_set_up_in_an_older_build_keeps_its_shape() {
        let folder = std::env::temp_dir().join(format!("sc-edge-visor-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("vr.toml"), "distance = 1.5\nvisor = true\nvisor_curve = 100\nvisor_up = -7\nvisor_wide = 70\n").unwrap();
        let s = page(&folder);
        bring_over(&s);
        let v = visor(&s);
        assert_eq!((v.wide, v.tall, v.far, v.size, v.up, v.curve), (70.0, 39.0, 1.5, 1.0, -7.0, 1.0));
        s.set("vr", "visor_tall", None, Some(60.into())).unwrap();
        bring_over(&s);
        assert_eq!(visor(&s).tall, 60.0, "once");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
