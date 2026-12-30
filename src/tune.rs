//! What you can tune: a profile per weapon and ship, the trigger's bump, your feet, delay and lead.
//! Values come in through `Knobs` (the settings app's `Settings`); untouched, everything feels as before.

use crate::dbox::Cue;
use crate::feel::{push, Effect, Feel, Push};
use crate::gamelog::Held;
use crate::item;
use crate::snapshot::{Mode, Place, Ship, Snapshot, Weapon};

/// The part of `Settings` (parts/CONTRACT.md) this needs.
pub trait Knobs {
    fn number(&self, id: &str) -> f64;
    fn flag(&self, id: &str) -> bool;
    fn text(&self, id: &str) -> String;
    fn row_number(&self, table: &str, row: &str, key: &str) -> f64;
    fn row_text(&self, table: &str, row: &str, key: &str) -> String;
}

impl Knobs for crate::settings::Settings {
    fn number(&self, id: &str) -> f64 {
        self.number(id)
    }
    fn flag(&self, id: &str) -> bool {
        self.flag(id)
    }
    fn text(&self, id: &str) -> String {
        self.text(id)
    }
    fn row_number(&self, table: &str, row: &str, key: &str) -> f64 {
        self.row_number(table, row, key)
    }
    fn row_text(&self, table: &str, row: &str, key: &str) -> String {
        self.row_text(table, row, key)
    }
}

/// One weapon's or ship's own values. 1.0 and 0 are "as made".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    /// Grips.
    pub strength: f32,
    /// Force at the trigger.
    pub trigger: f32,
    /// The bump moved along the pull, in tenths: negative is sooner.
    pub bump: i8,
    /// Seconds the game's shots are felt later.
    pub delay: f64,
}

impl Default for Profile {
    fn default() -> Self {
        Profile { strength: 1.0, trigger: 1.0, bump: 0, delay: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grip {
    /// Left foot left grip, right foot right grip.
    #[default]
    Alternate,
    Both,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feet {
    pub walk: f32,
    pub run: f32,
    pub jump: f32,
    pub land: f32,
    pub grip: Grip,
    pub secs: f64,
}

impl Default for Feet {
    fn default() -> Self {
        Feet { walk: 1.0, run: 1.0, jump: 1.0, land: 1.0, grip: Grip::Alternate, secs: 0.035 }
    }
}

impl Feet {
    /// A footfall. The game's figure is about 0.3 walking and 0.8 sprinting.
    pub fn step(&self, right: bool, strength: f32) -> Push {
        let k = if strength > 0.55 { self.run } else { self.walk };
        // The right motor is the weaker to the hand, so more of it.
        let (l, r) = ((0.09 + 0.20 * strength) * k, (0.12 + 0.25 * strength) * k);
        let (l, r) = match self.grip {
            Grip::Alternate if right => (0.0, r),
            Grip::Alternate => (l, 0.0),
            Grip::Both => (l, r),
            Grip::Left => (l, 0.0),
            Grip::Right => (0.0, r),
        };
        push(l.min(1.0), r.min(1.0), self.secs)
    }

    pub fn leap(&self, landed: bool, strength: f32) -> Push {
        if landed {
            push(((0.25 + 0.65 * strength) * self.land).min(1.0), ((0.10 + 0.30 * strength) * self.land).min(1.0), 0.09)
        } else {
            let k = ((0.10 + 0.20 * strength) * self.jump).min(1.0);
            push(k, k, 0.05)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sync {
    pub lead_on: bool,
    /// Seconds ahead of a steady rhythm.
    pub lead: f64,
    pub delay_shots: f64,
    pub delay_steps: f64,
}

/// Everything tunable, read once whenever the settings change.
#[derive(Default)]
pub struct Tune {
    pub bump: i8,
    pub feet: Feet,
    pub sync: Sync,
    pub weapons: std::collections::HashMap<String, Profile>,
    pub ships: std::collections::HashMap<String, Profile>,
    /// The engine hum, by maker, and its strength by ship.
    pub makers: std::collections::HashMap<String, crate::hum::Own>,
    pub hums: std::collections::HashMap<String, f32>,
}

/// A hand weapon's row: its class without the paint.
pub fn weapon_key(class: &str) -> String {
    class.to_ascii_lowercase().split('_').take(4).collect::<Vec<_>>().join("_")
}

/// A ship gun's row: "KLWE_LaserRepeater_S5_1010359210049" without its own number.
pub fn gun_key(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    match name.rsplit_once('_') {
        Some((kind, n)) if n.len() > 4 && n.bytes().all(|b| b.is_ascii_digit()) => kind.into(),
        _ => name,
    }
}

fn profile(k: &impl Knobs, table: &str, row: &str) -> Profile {
    let n = |key| k.row_number(table, row, key);
    Profile { strength: n("strength") as f32 / 100.0, trigger: n("trigger") as f32 / 100.0, bump: n("bump") as i8, delay: n("delay") / 1000.0 }
}

impl Tune {
    /// `weapons`, `guns` and `ships` are the row ids the page lists.
    pub fn read(k: &impl Knobs, weapons: &[String], guns: &[String], ships: &[String]) -> Tune {
        let p = |id: &str| k.number(id) as f32 / 100.0;
        Tune {
            bump: k.number("haptics.bump") as i8,
            feet: Feet {
                walk: p("haptics.walk"),
                run: p("haptics.run"),
                jump: p("haptics.jump"),
                land: p("haptics.land"),
                grip: match k.text("haptics.grip").as_str() {
                    "both" => Grip::Both,
                    "left" => Grip::Left,
                    "right" => Grip::Right,
                    _ => Grip::Alternate,
                },
                secs: k.number("haptics.step_length") / 1000.0,
            },
            sync: Sync {
                lead_on: k.flag("haptics.lead"),
                lead: k.number("haptics.lead_ms") / 1000.0,
                delay_shots: k.number("haptics.delay_shots") / 1000.0,
                delay_steps: k.number("haptics.delay_steps") / 1000.0,
            },
            // Hand and ship weapons are apart on the page, and never share a name.
            weapons: weapons.iter().map(|w| (w.clone(), profile(k, "haptics.weapon", w))).chain(guns.iter().map(|g| (g.clone(), profile(k, "haptics.gun", g)))).collect(),
            ships: ships.iter().map(|s| (s.clone(), profile(k, "haptics.ship", s))).collect(),
            makers: crate::hum::MAKERS.iter().map(|(m, _)| {
                let part = |key| k.row_number("haptics.maker", m, key) as f32 / 100.0;
                ((*m).to_owned(), crate::hum::Own { strength: part("strength"), speed: part("speed"), voice: crate::hum::Voice::named(&k.row_text("haptics.maker", m, "runs")) })
            }).collect(),
            hums: ships.iter().map(|s| (s.clone(), k.row_number("haptics.ship", s, "hum") as f32 / 100.0)).collect(),
        }
    }

    pub fn weapon(&self, key: &str) -> Profile {
        self.weapons.get(key).copied().unwrap_or_default()
    }

    pub fn ship(&self, class: &str) -> Profile {
        self.ships.get(&class.to_ascii_lowercase()).copied().unwrap_or_default()
    }

    /// Your changes to a ship's engine hum: the maker's row, and the ship's own strength.
    pub fn hum(&self, class: &str) -> crate::hum::Own {
        let own = self.makers.get(&crate::hum::maker(class)).copied().unwrap_or_default();
        crate::hum::Own { strength: own.strength * self.hums.get(&class.to_ascii_lowercase()).copied().unwrap_or(1.0), ..own }
    }

    /// Moves a gun's bump, and with it the point where its own shot is felt. Also sets the force.
    pub fn shape(&self, mut f: Feel, p: Profile) -> Feel {
        let by = self.bump.saturating_add(p.bump).clamp(-3, 3);
        if f == crate::feel::LOOSE {
            return f;
        }
        let place = |v: u8, low: i8, high: i8| (v as i8 + by).clamp(low, high) as u8;
        let shift = |e: Effect| match e {
            Effect::Break { from, to, force } => {
                let from = place(from, 2, 7);
                Effect::Break { from, to: place(to, from as i8 + 1, 8), force }
            }
            Effect::Resist { from, force } => Effect::Resist { from: place(from, 0, 9), force },
            e => e,
        };
        let force = |e: Effect| if p.trigger == 1.0 { e } else { e.scaled(p.trigger) };
        f.rest = force(shift(f.rest));
        f.pulled = force(shift(f.pulled));
        f.at = (i16::from(f.at) + 25 * i16::from(by)).clamp(10, 250) as u8;
        f
    }
}

/// A steady rhythm (auto fire, running): the first beats pass, then each next one is played a little early.
#[derive(Default)]
pub struct Rhythm {
    at: f64,
    gap: f64,
    steady: u8,
    push: Option<Push>,
    early: Option<f64>,
}

impl Rhythm {
    /// A beat the game told. False if it has been felt already.
    pub fn real(&mut self, t: f64, push: Push) -> bool {
        let played = self.early.take().is_some_and(|e| t - e < self.gap * 0.6);
        let gap = t - self.at;
        self.steady = if self.at > 0.0 && (gap - self.gap).abs() < self.gap * 0.2 { self.steady.saturating_add(1) } else { 0 };
        (self.at, self.gap, self.push) = (t, gap, Some(push));
        !played
    }

    /// The next beat, if it is time to play it ahead.
    pub fn due(&mut self, t: f64, lead: f64) -> Option<Push> {
        // Nothing came: it has stopped.
        if self.early.is_some() && t > self.at + self.gap * 1.6 {
            self.stop();
        }
        let ready = self.steady >= 2 && self.early.is_none() && (0.04..1.2).contains(&self.gap) && lead > 0.0 && lead < self.gap;
        if ready && t >= self.at + self.gap - lead && t < self.at + self.gap {
            self.early = Some(t);
            return self.push;
        }
        None
    }

    pub fn stop(&mut self) {
        (self.steady, self.early) = (0, None);
    }
}

/// A feel's test without the game: what the app should think you hold or fly.
/// `what` is "weapon" (row: hand weapon class), "gun" (ship gun class) or "ship" (ship class).
pub fn preview(what: &str, row: &str) -> (Snapshot, Held) {
    let mut s = Snapshot { in_game: true, health: Some(1.0), heart: 70.0, ..Snapshot::default() };
    let mut held = Held::empty();
    match what {
        "weapon" => {
            held.kind = item::classify(row, None);
            held.class = row.into();
        }
        _ => {
            s.place = Place::Seat;
            s.seat = "test".into();
            s.mode = Mode::Combat as i32;
            let mut ship = Ship { name: "Test".into(), guns: true, ..Ship::default() };
            if what == "gun" {
                ship.weapons = vec![Weapon { name: row.into(), powered: true, selected: true }];
            } else {
                ship.class = row.into();
                s.mode = Mode::Flight as i32;
                (ship.speed, ship.boosting, ship.boost, ship.boost_left) = (150.0, true, 0.6, Some(1.0));
            }
            s.ship = Some(ship);
        }
    }
    (s, held)
}

/// The hand weapons the page lists: class and the game's name for it.
pub const WEAPON_ROWS: &[(&str, &str)] = &[
    ("apar_hmg_ballistic_01", "Vendetta HMG"),
    ("apar_special_ballistic_01", "Scourge Railgun"),
    ("apar_special_ballistic_02", "Animus Missile Launcher"),
    ("asad_rifle_energy_01", "Model-K2 Rifle"),
    ("behr_glauncher_ballistic_01", "GP-33 MOD Grenade Launcher"),
    ("behr_lmg_ballistic_01", "FS-9 LMG"),
    ("behr_pistol_ballistic_01", "S-38 Pistol"),
    ("behr_rifle_ballistic_01", "P4-AR Rifle"),
    ("behr_rifle_ballistic_02", "P8-ARM Rifle Magazine (30 cap)"),
    ("behr_rifle_ballistic_03", "CQ7 Rifle"),
    ("behr_shotgun_ballistic_01", "BR-2 Shotgun"),
    ("behr_smg_ballistic_01", "P8-SC SMG"),
    ("behr_sniper_ballistic_01", "P6-LR Sniper Rifle"),
    ("gmni_lmg_ballistic_01", "F55 LMG"),
    ("gmni_pistol_ballistic_01", "LH86 Pistol"),
    ("gmni_rifle_ballistic_01", "S71 Rifle"),
    ("gmni_shotgun_ballistic_01", "R97 Shotgun"),
    ("gmni_smg_ballistic_01", "C54 SMG"),
    ("gmni_sniper_ballistic_01", "A03 Sniper Rifle"),
    ("hdgw_pistol_ballistic_01", "Salvo Frag Pistol"),
    ("hdgw_rifle_ballistic_01", "Arlington Rifle"),
    ("klwe_lmg_energy_01", "Demeco LMG"),
    ("klwe_pistol_energy_01", "Arclight Pistol"),
    ("klwe_rifle_energy_01", "Gallant Rifle"),
    ("klwe_smg_energy_01", "Lumin V SMG"),
    ("klwe_sniper_energy_01", "Arrowhead Sniper Rifle"),
    ("ksar_lmg_energy_01", "Verdict LMG"),
    ("ksar_pistol_ballistic_01", "Coda Pistol"),
    ("ksar_pistol_energy_01", "Hellion Pistol"),
    ("ksar_rifle_energy_01", "Karna Rifle"),
    ("ksar_shotgun_ballistic_01", "Ravager-212 Twin Shotgun"),
    ("ksar_shotgun_energy_01", "Devastator Shotgun"),
    ("ksar_smg_energy_01", "Custodian SMG"),
    ("ksar_sniper_ballistic_01", "Scalpel Sniper Rifle"),
    ("lbco_pistol_energy_01", "Yubarev Pistol"),
    ("lbco_rifle_energy_01", "Skarnov Rifle"),
    ("lbco_sniper_energy_01", "Atzkav Sniper Rifle"),
    ("none_lmg_ballistic_01", "Pulverizer LMG"),
    ("none_rifle_multi_01", "Killshot Rifle"),
    ("none_shotgun_ballistic_01", "Deadrig Shotgun"),
    ("none_smg_energy_01", "Ripper 'Sunblock' SMG"),
    ("none_special_ballistic_01", "Boomtube Rocket Launcher"),
    ("volt_lmg_energy_01", "Fresnel Energy LMG"),
    ("volt_pistol_energy_01", "Pulse Laser Pistol"),
    ("volt_rifle_energy_01", "Parallax Energy Assault Rifle"),
    ("volt_shotgun_energy_01", "Prism Laser Shotgun"),
    ("volt_smg_energy_01", "Quartz Energy SMG"),
    ("volt_sniper_energy_01", "Zenith Laser Sniper Rifle"),
];

/// The feet's test: four walking steps, six running, a jump and its landing. The cues that fall between
/// `from` and `to` seconds after the start; hold "weapon" preview with an empty row meanwhile.
pub fn feet_test(from: f64, to: f64) -> Vec<Cue> {
    let walk = (0..4).map(|i| (0.5 * f64::from(i), Cue::Step { right: i % 2 == 1, strength: 0.3 }));
    let run = (0..6).map(|i| (2.3 + 0.3 * f64::from(i), Cue::Step { right: i % 2 == 1, strength: 0.8 }));
    let jump = [(4.5, Cue::Leap { landed: false, strength: 0.6 }), (5.2, Cue::Leap { landed: true, strength: 0.7 })];
    walk.chain(run).chain(jump).filter(|(at, _)| *at >= from && *at < to).map(|(_, c)| c).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feel::single;

    #[test]
    fn untouched_is_as_made_and_the_bump_moves() {
        let f = single(3, 5, 5, push(0.4, 0.4, 0.1));
        let tune = Tune::default();
        assert_eq!(tune.shape(f, Profile::default()), f);
        let sooner = tune.shape(f, Profile { bump: -1, ..Profile::default() });
        assert_eq!((sooner.rest, sooner.at), (Effect::Break { from: 2, to: 4, force: 5 }, f.at - 25));
        assert_eq!(tune.shape(f, Profile { trigger: 0.0, ..Profile::default() }).rest, Effect::Off);
    }

    #[test]
    fn the_rows_and_the_feet_test() {
        assert!(WEAPON_ROWS.iter().all(|r| crate::arms::modes(r.0).is_some()));
        assert_eq!(feet_test(0.0, 6.0).len(), 12);
        assert!(feet_test(6.0, 9.0).is_empty());
    }

    #[test]
    fn rows_are_named_without_paint_or_number() {
        assert_eq!(weapon_key("hdgw_rifle_ballistic_01_tint02"), "hdgw_rifle_ballistic_01");
        assert_eq!(gun_key("KLWE_LaserRepeater_S5_1010359210049"), "klwe_laserrepeater_s5");
    }

    #[test]
    fn lead_plays_a_steady_beat_early_once_and_stops() {
        let p = push(0.5, 0.5, 0.03);
        let mut r = Rhythm::default();
        for i in 0..4 {
            assert!(r.real(1.0 + 0.1 * f64::from(i), p), "the first beats pass as they come");
        }
        assert!(r.due(1.35, 0.03).is_none(), "not yet");
        assert!(r.due(1.375, 0.03).is_some());
        assert!(!r.real(1.4, p), "felt already");
        assert!(r.due(1.475, 0.03).is_some(), "one extra after the last");
        assert!(r.due(1.58, 0.03).is_none());
        assert!(r.due(1.68, 0.03).is_none(), "and no more");
    }
}
