//! Two small menus worked from the pad, for what you change now and then and not all the time:
//! the ship's setup (R1 + touchpad) and the app's own options (Mute + touchpad).
//! D-pad chooses, Cross uses, Circle closes. While one is open those buttons do nothing else.

use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Ship,
    Options,
}

/// A row: what it says, what Cross does, and that thing's name in the game's action service, if it has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub label: &'static str,
    pub act: &'static str,
    pub cmd: &'static str,
}

const fn key(label: &'static str, act: &'static str, cmd: &'static str) -> Row {
    Row { label, act, cmd }
}

/// Without a key in the game's own defaults: only the action service can do it.
const fn only(label: &'static str, cmd: &'static str) -> Row {
    Row { label, act: "none", cmd }
}

const fn own(label: &'static str, act: &'static str) -> Row {
    Row { label, act, cmd: "" }
}

/// The game's default keys. Rows that have none show only while the game takes them directly.
pub const SHIP: &[Row] = &[
    key("missiles + / gimbal", "key:g", ""),
    key("missiles reset", "key:lalt+g", ""),
    key("next gun group / missile", "step:down", ""),
    key("decoy burst +", "key:ralt+h", ""),
    key("decoy burst \u{2212}", "key:lalt+h", ""),
    key("aim mode", "key:ralt+g", ""),
    key("VTOL", "key:k", "v_vtol_toggle"),
    key("wing shape", "key:lalt+k", "v_transform_cycle"),
    only("lag pips", "v_weapon_pip_toggle_lead_lag"),
    only("staggered fire", "v_weapon_staggered_fire_toggle"),
    only("precision lines", "v_weapon_pip_prec_line_toggle"),
    only("aim assist (ESP)", "v_ifcs_toggle_esp"),
    only("gravity hold", "v_ifcs_gravity_compensation_toggle"),
    only("proximity assist", "v_ifcs_proximity_assist_toggle"),
];

pub const OPTIONS: &[Row] = &[
    own("HUD design", "hud-design"),
    own("HUD amount", "hud-detail"),
    own("HUD bigger", "hud-bigger"),
    own("HUD smaller", "hud-smaller"),
    own("HUD up", "hud-up"),
    own("HUD down", "hud-down"),
    own("HUD left", "hud-left"),
    own("HUD right", "hud-right"),
    own("triggers +", "triggers-up"),
    own("triggers \u{2212}", "triggers-down"),
    own("rumble +", "rumble-up"),
    own("rumble \u{2212}", "rumble-down"),
    own("gyro aim", "gyro"),
    own("hide HUD", "hud"),
    own("clear cards", "clear"),
    own("visor: move parts", "visor-edit"),
    own("visor: eye check", "eye-check"),
    own("reset buttons", "reset"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Menu {
    pub kind: Kind,
    pub at: usize,
    /// The game shows in a headset: what is only for there comes along.
    pub vr: bool,
}

impl Menu {
    /// `direct`: what the game's action service takes now.
    pub fn rows(&self, direct: &HashSet<String>) -> Vec<Row> {
        let all = match self.kind {
            Kind::Ship => SHIP,
            Kind::Options => OPTIONS,
        };
        all.iter().filter(|r| if matches!(r.act, "visor-edit" | "eye-check") { self.vr } else { r.act != "none" || direct.contains(r.cmd) }).copied().collect()
    }

    pub fn title(&self) -> &'static str {
        match self.kind {
            Kind::Ship => "SHIP SETUP",
            Kind::Options => "OPTIONS",
        }
    }

    /// Moves the choice, round the ends of `len` rows.
    pub fn go(&mut self, by: isize, len: usize) {
        self.at = (self.at as isize + by).rem_euclid(len as isize) as usize;
    }
}
