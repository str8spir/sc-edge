//! Each hand weapon's fire modes and their feels, from the game's own data (scunpacked items.json,
//! fetched 27 December 2026), in the order the game steps through them.

use crate::feel::{beam, push, single, Effect, Feel, Push, LOOSE};

/// Shoots on, `rpm` a minute: `rest` breaks like a trigger, then `shake` runs while held.
const fn rapid(rest: (u8, u8, u8), shake: (u8, u8, u8), rpm: u16, shot: Push) -> Feel {
    Feel {
        rest: Effect::Break { from: rest.0, to: rest.1, force: rest.2 },
        pulled: Effect::Shake { from: shake.0, force: shake.1, hz: shake.2 },
        at: rest.1 * 25,
        beat: Some((shot, rpm as f64 / 60.0)),
        ..LOOSE
    }
}

const fn burst(e: (u8, u8, u8), shots: u8, rpm: u16, shot: Push) -> Feel {
    let e2 = Effect::Break { from: e.0, to: e.1, force: e.2 };
    Feel { rest: e2, pulled: e2, at: e.1 * 25, burst: shots, beat: Some((shot, rpm as f64 / 60.0)), ..LOOSE }
}

const fn charge(low: u8, high: u8, secs: f32, kick: Push) -> Feel {
    Feel {
        rest: Effect::Resist { from: 2, force: low },
        pulled: Effect::Resist { from: 2, force: high },
        at: 60,
        kick: Some(kick),
        charge: secs,
        ..LOOSE
    }
}

pub type Modes = &'static [(&'static str, Feel)];

/// Sorted by class.
pub const ARMS: &[(&str, Modes)] = &[
    ("apar_hmg_ballistic_01", &[("AUTO", rapid((2, 6, 6), (2, 8, 17), 1000, push(0.75, 0.35, 0.045)))]),
    ("apar_special_ballistic_01", &[("CHARGE", Feel { buzz: true, ..charge(3, 8, 2.0, push(1.0, 0.7, 0.2)) })]),
    ("apar_special_ballistic_02", &[("SINGLE", single(2, 7, 7, push(0.7, 0.5, 0.35)))]),
    ("asad_rifle_energy_01", &[("AUTO", rapid((2, 5, 3), (2, 3, 28), 560, push(0.1, 0.45, 0.03))), ("SINGLE", single(3, 5, 5, push(0.25, 0.75, 0.07)))]),
    ("behr_glauncher_ballistic_01", &[("SINGLE", single(2, 6, 7, push(0.95, 0.2, 0.14)))]),
    ("behr_lmg_ballistic_01", &[("AUTO", rapid((2, 6, 6), (2, 7, 11), 650, push(0.55, 0.35, 0.05)))]),
    ("behr_pistol_ballistic_01", &[("SINGLE", single(2, 4, 3, push(0.15, 0.55, 0.05)))]),
    ("behr_rifle_ballistic_01", &[("AUTO", rapid((2, 5, 5), (2, 5, 13), 810, push(0.3, 0.4, 0.035))), ("SINGLE", single(2, 4, 4, push(0.35, 0.45, 0.05)))]),
    ("behr_rifle_ballistic_02", &[("SINGLE", single(2, 5, 6, push(0.55, 0.45, 0.07)))]),
    ("behr_rifle_ballistic_03", &[("AUTO", rapid((2, 5, 5), (2, 5, 11), 650, push(0.32, 0.35, 0.04))), ("BURST", burst((3, 5, 5), 4, 680, push(0.35, 0.4, 0.04)))]),
    ("behr_shotgun_ballistic_01", &[("SINGLE", single(3, 6, 8, push(1.0, 0.55, 0.15)))]),
    ("behr_smg_ballistic_01", &[("AUTO", rapid((2, 3, 3), (2, 3, 13), 800, push(0.15, 0.38, 0.028))), ("BURST", burst((2, 4, 4), 3, 850, push(0.18, 0.42, 0.03)))]),
    ("behr_sniper_ballistic_01", &[("SINGLE", single(3, 7, 8, push(1.0, 0.7, 0.18)))]),
    ("gmni_lmg_ballistic_01", &[("AUTO", rapid((2, 6, 6), (2, 5, 20), 1200, push(0.38, 0.45, 0.028)))]),
    ("gmni_pistol_ballistic_01", &[("AUTO", rapid((2, 4, 3), (2, 3, 16), 950, push(0.18, 0.5, 0.025)))]),
    ("gmni_rifle_ballistic_01", &[("SINGLE", single(2, 5, 5, push(0.4, 0.45, 0.06)))]),
    ("gmni_shotgun_ballistic_01", &[("AUTO", rapid((3, 5, 7), (3, 7, 8), 455, push(0.8, 0.45, 0.07))), ("SINGLE", single(3, 7, 8, push(1.0, 0.65, 0.18)))]),
    ("gmni_smg_ballistic_01", &[("AUTO", rapid((2, 3, 3), (2, 3, 15), 925, push(0.1, 0.45, 0.022)))]),
    ("gmni_sniper_ballistic_01", &[("SINGLE", single(2, 6, 6, push(0.7, 0.6, 0.1)))]),
    ("hdgw_pistol_ballistic_01", &[("CHARGE", charge(2, 6, 1.0, push(0.7, 0.8, 0.14)))]),
    ("hdgw_rifle_ballistic_01", &[("SLUG", Feel { lever: true, ..single(3, 6, 6, push(0.75, 0.45, 0.1)) }), ("SHOTGUN", Feel { lever: true, ..single(4, 7, 8, push(1.0, 0.8, 0.2)) })]),
    ("klwe_lmg_energy_01", &[("AUTO", rapid((2, 6, 4), (2, 5, 40), 800, push(0.25, 0.6, 0.03)))]),
    ("klwe_pistol_energy_01", &[("BURST", burst((2, 4, 3), 3, 700, push(0.05, 0.55, 0.035))), ("SINGLE", single(2, 4, 2, push(0.05, 0.6, 0.05)))]),
    ("klwe_rifle_energy_01", &[("BURST 3", burst((3, 5, 4), 3, 900, push(0.1, 0.55, 0.03))), ("BURST 5", burst((3, 5, 4), 5, 825, push(0.08, 0.48, 0.028)))]),
    ("klwe_smg_energy_01", &[("BURST", burst((2, 4, 3), 3, 700, push(0.08, 0.5, 0.03)))]),
    ("klwe_sniper_energy_01", &[("CHARGE", charge(3, 6, 0.5, push(0.35, 1.0, 0.12)))]),
    ("ksar_lmg_energy_01", &[("AUTO 600", rapid((2, 6, 4), (2, 4, 30), 600, push(0.2, 0.5, 0.03))), ("AUTO 222", rapid((2, 6, 4), (2, 7, 4), 222, push(0.55, 0.65, 0.08))), ("AUTO 300", Feel { spin: 1.0, ..rapid((2, 6, 4), (2, 6, 5), 300, push(0.45, 0.6, 0.07)) })]),
    ("ksar_pistol_ballistic_01", &[("SINGLE", single(2, 6, 7, push(0.8, 0.5, 0.1)))]),
    ("ksar_pistol_energy_01", &[("SINGLE", single(3, 5, 4, push(0.3, 0.75, 0.08)))]),
    ("ksar_rifle_energy_01", &[("AUTO", rapid((2, 5, 3), (2, 4, 30), 600, push(0.15, 0.5, 0.03))), ("CHARGE", charge(3, 8, 2.0, push(0.6, 1.0, 0.18)))]),
    ("ksar_shotgun_ballistic_01", &[("SINGLE", single(3, 5, 7, push(0.95, 0.55, 0.1)))]),
    ("ksar_shotgun_energy_01", &[("CHARGE", charge(3, 8, 2.5, push(0.8, 0.9, 0.18)))]),
    ("ksar_smg_energy_01", &[("AUTO", rapid((2, 3, 1), (2, 2, 39), 800, push(0.06, 0.42, 0.022))), ("CHARGE", Feel { burst: 8, beat: Some((push(0.3, 0.8, 0.05), 5.0)), ..charge(2, 7, 3.0, push(0.3, 0.8, 0.05)) })]),
    ("ksar_sniper_ballistic_01", &[("BURST", burst((3, 6, 6), 3, 600, push(0.6, 0.5, 0.05))), ("SINGLE", single(3, 7, 7, push(1.0, 0.6, 0.15)))]),
    ("lbco_pistol_energy_01", &[("SINGLE", Feel { crackle: true, ..single(2, 5, 3, push(0.1, 0.65, 0.07)) })]),
    ("lbco_rifle_energy_01", &[("AUTO", Feel { crackle: true, ..rapid((2, 5, 3), (2, 3, 19), 375, push(0.08, 0.55, 0.04)) }), ("SINGLE", Feel { crackle: true, ..single(2, 5, 3, push(0.12, 0.7, 0.08)) })]),
    ("lbco_sniper_energy_01", &[("SINGLE", single(3, 6, 6, push(0.45, 1.0, 0.22)))]),
    ("none_lmg_ballistic_01", &[("AUTO", rapid((2, 6, 6), (2, 8, 6), 355, push(0.9, 0.35, 0.07)))]),
    ("none_rifle_multi_01", &[("SINGLE", single(2, 5, 5, push(0.35, 0.5, 0.05)))]),
    ("none_shotgun_ballistic_01", &[("SINGLE", single(4, 8, 8, push(1.0, 0.4, 0.25)))]),
    ("none_smg_energy_01", &[("BEAM", beam(1, 3, 3, 35, push(0.05, 0.3, 0.25)))]),
    ("none_special_ballistic_01", &[("SINGLE", single(3, 7, 8, push(1.0, 0.4, 0.4)))]),
    ("volt_lmg_energy_01", &[("AUTO", rapid((2, 6, 4), (2, 4, 27), 550, push(0.18, 0.55, 0.03)))]),
    ("volt_pistol_energy_01", &[("AUTO", rapid((2, 4, 1), (2, 2, 25), 500, push(0.05, 0.45, 0.025)))]),
    ("volt_rifle_energy_01", &[("BEAM", beam(1, 3, 3, 45, push(0.05, 0.35, 0.25))), ("AUTO", rapid((2, 5, 3), (2, 4, 30), 600, push(0.12, 0.48, 0.03)))]),
    ("volt_shotgun_energy_01", &[("SLUG", single(2, 5, 6, push(0.5, 0.8, 0.1))), ("SHOTGUN", single(3, 6, 7, push(0.85, 0.9, 0.16)))]),
    ("volt_smg_energy_01", &[("BEAM", beam(1, 2, 2, 50, push(0.0, 0.25, 0.25)))]),
    ("volt_sniper_energy_01", &[("CHARGE", charge(2, 8, 3.5, push(0.7, 1.0, 0.25)))]),
];

/// The modes of a weapon by its class; paints are of the gun they are on.
pub fn modes(class: &str) -> Option<Modes> {
    let key = class.to_ascii_lowercase().split('_').take(4).collect::<Vec<_>>().join("_");
    ARMS.binary_search_by(|a| a.0.cmp(key.as_str())).ok().map(|i| ARMS[i].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_weapon_is_found_and_paints_too() {
        assert!(ARMS.windows(2).all(|w| w[0].0 < w[1].0), "the table must be sorted");
        let names = |c| modes(c).map(|m| m.iter().map(|m| m.0).collect::<Vec<_>>());
        assert_eq!(names("hdgw_rifle_ballistic_01_tint02"), Some(vec!["SLUG", "SHOTGUN"]));
        assert_eq!(names("gmni_shotgun_ballistic_01"), Some(vec!["AUTO", "SINGLE"]));
        assert_eq!(names("behr_rifle_ballistic_02"), Some(vec!["SINGLE"]));
        assert_eq!(names("utfl_crossbow_ballistic_01"), None);
    }
}
