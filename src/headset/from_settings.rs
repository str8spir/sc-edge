//! The headset's options from the settings window (pages/vr.toml, parts contract v1).

use super::{stage::Boxes, visor::Set, Headset, Options};
use crate::draw::Picture;
use crate::settings::Settings;

fn options(s: &Settings, off_in_toml: bool) -> Options {
    Options {
        steamvr: s.flag("vr.steamvr") && !off_in_toml,
        kneeboard: s.flag("vr.kneeboard"),
        port: s.text("vr.port").trim().parse().unwrap_or(Options::default().port),
        distance: s.number("vr.distance") as f32,
        below: s.number("vr.below") as f32,
        width: s.number("vr.width") as f32,
        visor: Set {
            on: s.flag("vr.visor"),
            wide: s.number("vr.visor_wide") as f32,
            curve: s.number("vr.visor_curve") as f32 / 100.0,
            up: s.number("vr.visor_up") as f32,
            plain: s.text("vr.visor_without") == "plain",
            rim: s.flag("vr.visor_rim"),
        },
    }
}

/// Keeps the headset and the settings page in step. Call it from the main loop.
#[derive(Default)]
pub struct Link {
    seen: Option<u64>,
    told: (String, String),
}

impl Link {
    /// Hands the window the older values from sc-edge.toml, which count until you move a slider.
    pub fn new(s: &Settings, c: &crate::config::Config) -> Self {
        for (name, v) in [("vr_distance", c.vr_distance), ("vr_below", c.vr_below), ("vr_width", c.vr_width)] {
            s.set_base(name, f64::from(v));
        }
        Link::default()
    }

    pub fn step(&mut self, headset: &Headset, s: &Settings, off_in_toml: bool, sample: impl Fn() -> Picture, visor: impl Fn() -> Boxes) {
        if self.seen != Some(s.revision()) {
            self.seen = Some(s.revision());
            headset.options(options(s, off_in_toml));
        }
        for c in s.commands("vr") {
            if c.name == "test" {
                headset.test(sample(), 10);
            }
            // As if the helmet were put on, and taken off again.
            if c.name == "visor" {
                headset.sample(visor(), 12);
            }
        }
        let now = {
            let h = headset.lock();
            (h.steamvr_state.clone(), h.kneeboard_state.clone())
        };
        if now != self.told {
            s.publish("vr", serde_json::json!({ "steamvr": now.0, "openkneeboard": now.1 }));
            self.told = now;
        }
    }
}
