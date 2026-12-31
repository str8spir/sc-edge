//! The headset's options from the settings window (pages/vr.toml, parts contract v1).

use super::{gaze::{for_the_game, Found, Seen, Wish}, stage::Boxes, visor::{Set, Spot, SPOTS}, Headset, Options};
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

/// What your eyes do, as the page has it.
pub fn gaze(s: &Settings) -> Wish {
    let n = |id: &str| s.number(id) as f32;
    Wish {
        on: s.flag("vr.gaze"),
        all: s.text("vr.gaze_parts") == "all",
        after: n("vr.gaze_after"),
        times: n("vr.gaze_times") / 100.0,
        inward: n("vr.gaze_in"),
        clear: n("vr.gaze_clear") / 100.0,
        ring: s.flag("vr.gaze_ring"),
        shift: [n("vr.gaze_across"), n("vr.gaze_up")],
        stretch: [n("vr.gaze_wide") / 100.0, n("vr.gaze_tall") / 100.0],
    }
    .sane()
}

/// Keeps what the eye check found, and says it in words. True if it is good.
pub fn checked(s: &Settings, found: &Found) -> Result<(bool, Vec<String>), String> {
    let lines = match found {
        Found::NoGaze => vec!["SteamVR gives no gaze.".into(), "Switch eye tracking on in your headset's own software. If it is on, switch it off and on again, and keep the headset on.".into()],
        Found::Unsteady => vec!["Your gaze did not follow the dots.".into(), "Calibrate the eye tracking in your headset's own software, then try again with your head held still.".into()],
        Found::Good { shift, stretch, left } => {
            let tenth = |v: f32| Value::from((f64::from(v) * 10.0).round() / 10.0);
            let whole = |v: f32| Value::from((v * 100.0).round() as i64);
            let all = [("gaze_across", tenth(shift[0])), ("gaze_up", tenth(shift[1])), ("gaze_wide", whole(stretch[0])), ("gaze_tall", whole(stretch[1]))];
            // All of it or nothing.
            if let Some((key, v)) = all.iter().find(|(key, v)| !s.suits("vr", key, v)) {
                return Err(format!("vr.{key} cannot be {v}"));
            }
            for (key, v) in all {
                s.set("vr", key, None, Some(v))?;
            }
            let off = |v: f32, over: &str, under: &str| if v.abs() < 0.3 { None } else { Some(format!("{:.1}\u{b0} too far {}", v.abs(), if v < 0.0 { over } else { under })) };
            let was: Vec<String> = [off(shift[0], "to the right", "to the left"), off(shift[1], "up", "down")].into_iter().flatten().collect();
            let was = if was.is_empty() { "The tracker has your gaze right.".to_owned() } else { format!("The tracker had your gaze {}. SC Edge now makes up for it.", was.join(" and ")) };
            let mut lines = vec![was, format!("What is left is {left:.1}\u{b0} on average.")];
            if !shift.iter().all(|v| v.abs() < 0.3) {
                let [x, y] = for_the_game(*shift);
                lines.push("For the game's own eye cursor, type these into its console, one by one:".into());
                lines.extend([x, y]);
                lines.push("If the cursor gets worse, turn the signs round.".into());
            }
            lines
        }
    };
    Ok((matches!(found, Found::Good { .. }), lines))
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

/// Saves what the sticks changed, and leaves the rest of the page alone.
pub fn save(s: &Settings, old: &Set, new: &Set) -> Result<(), String> {
    for (row, key, value) in changes(old, new) {
        s.set("vr", key, row.map(|r| ("part", r)), Some(value))?;
    }
    Ok(())
}

/// Up to 0.30 the visor's height went by its width, and it stood as far away as the ordinary HUD. One set up then keeps
/// its shape. What is on it no longer shrinks with the width, which made it hard to read.
fn bring_over(s: &Settings) {
    if !s.changed("vr", "visor") || ["visor_tall", "visor_far"].iter().any(|k| s.changed("vr", k)) {
        // 0.31.0 had both already, and did not write down that it was there.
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
        gaze: gaze(s),
    }
}

/// What the page asks for that takes more than the headset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    /// To set the visor up with the pad.
    pub edit: bool,
    pub eye_check: bool,
}

/// Keeps the headset and the settings page in step. Call it from the main loop.
#[derive(Default)]
pub struct Link {
    seen: Option<u64>,
    told: (String, String, bool, &'static str, [String; 2]),
}

impl Link {
    /// Hands the window the older values from sc-edge.toml, which count until you move a slider. `older`: the settings
    /// were last used by a build before 0.31.
    pub fn new(s: &Settings, c: &crate::config::Config, older: bool) -> Self {
        for (name, v) in [("vr_distance", c.vr_distance), ("vr_below", c.vr_below), ("vr_width", c.vr_width)] {
            s.set_base(name, f64::from(v));
        }
        if older {
            bring_over(s);
        }
        Link::default()
    }

    pub fn step(&mut self, headset: &Headset, s: &Settings, off_in_toml: bool, sample: impl Fn() -> Picture, visor: impl Fn() -> Boxes) -> Asked {
        let mut ask = Asked::default();
        if self.seen != Some(s.revision()) {
            self.seen = Some(s.revision());
            headset.options(options(s, off_in_toml));
        }
        for c in s.commands("vr") {
            if c.name == "test" {
                headset.test(sample(), 10);
            }
            ask.edit |= c.name == "visor-edit";
            ask.eye_check |= c.name == "eye-check";
            // As if the helmet were put on, and taken off again.
            if c.name == "visor" {
                headset.sample(visor(), 12);
            }
            if c.name == "gaze" {
                headset.sample(visor(), 30);
                headset.try_eyes(30);
            }
        }
        let seen = headset.seen();
        let now = {
            let h = headset.lock();
            let eyes = if h.stage.wants_eyes() { h.stage.seen().word() } else { "" };
            (h.steamvr_state.clone(), h.kneeboard_state.clone(), seen, eyes, for_the_game([s.number("vr.gaze_across") as f32, s.number("vr.gaze_up") as f32]))
        };
        if now != self.told {
            let parts: Vec<_> = SPOTS.iter().map(|(id, name)| serde_json::json!({ "id": id, "name": name })).collect();
            s.publish("vr", serde_json::json!({ "steamvr": now.0, "openkneeboard": now.1, "seen": now.2, "parts": parts, "eyes": now.3, "live": now.3 == Seen::At([0.0; 2]).word(), "game": now.4 }));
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
        save(&s, &Set::default(), &new).unwrap();
        let near = |a: Set, b: Set| changes(&a, &b).is_empty();
        assert!(near(visor(&s), new), "{:?}", visor(&s));
        assert!(near(visor(&page(&folder)), new), "and after a new start");
        // Back to where it was: nothing of it stays behind.
        save(&s, &new, &Set::default()).unwrap();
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
        // 0.31.0 left no word that it was there: what was set in it stays.
        s.set("vr", "visor_tall", None, Some(80.into())).unwrap();
        s.set("vr", "visor_far", None, None).unwrap();
        bring_over(&s);
        assert_eq!((visor(&s).tall, visor(&s).far), (80.0, 1.0));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_eye_check_is_kept_and_told() {
        let dir = std::env::temp_dir().join(format!("sc-edge-gaze-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let s = page(&dir);
        assert_eq!(gaze(&s), Wish::default());
        let (good, lines) = checked(&s, &Found::Good { shift: [2.24, -1.36], stretch: [1.11, 0.91], left: 0.4 }).unwrap();
        assert!(good && lines[0].contains("2.2\u{b0} too far to the left and 1.4\u{b0} too far up"), "{lines:?}");
        assert!(lines.contains(&"r_StereoEyeTrackingCalibrationX 0.039".to_owned()), "{lines:?}");
        assert_eq!((gaze(&s).shift, gaze(&s).stretch), ([2.2, -1.4], [1.11, 0.91]));
        let (good, lines) = checked(&s, &Found::Good { shift: [0.1, 0.0], stretch: [1.0; 2], left: 0.2 }).unwrap();
        assert!(good && lines.len() == 2 && gaze(&s).shift == [0.1, 0.0]);
        assert!(checked(&s, &Found::Good { shift: [3.0, 12.0], stretch: [1.0; 2], left: 0.2 }).is_err() && gaze(&s).shift == [0.1, 0.0]);
        assert!(!checked(&s, &Found::NoGaze).unwrap().0 && !checked(&s, &Found::Unsteady).unwrap().0 && gaze(&s).shift == [0.1, 0.0]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
