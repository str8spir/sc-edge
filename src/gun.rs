//! Guns by what they shoot: ship guns from the names the game shows, personal ones from their class.

use crate::feel::{self, beam, push, Effect, Feel, Push, LOOSE};
use crate::gamelog::Held;
use crate::item::Kind;
use crate::snapshot::Weapon;
use crate::tables::{FPS_GUNS, SHIP_GUNS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    LaserRepeater,
    LaserCannon,
    LaserScatter,
    BallisticRepeater,
    BallisticGatling,
    BallisticCannon,
    BallisticScatter,
    Distortion,
    Neutron,
    Plasma,
    Tachyon,
    MassDriver,
    Rocket,
    Beam,
    Emp,
}

impl Family {
    /// Which of several guns is the one felt.
    fn weight(self) -> u8 {
        use Family::*;
        match self {
            MassDriver | Tachyon => 9,
            BallisticCannon => 8,
            BallisticScatter => 7,
            LaserCannon | Plasma | Neutron | LaserScatter => 6,
            BallisticGatling => 5,
            Distortion | Rocket => 4,
            BallisticRepeater => 3,
            LaserRepeater => 2,
            Beam | Emp => 1,
        }
    }
}

/// Family, shots a minute and size of a ship gun; by its name, or by the words in it.
pub fn look_up(name: &str) -> Option<(Family, u16, u8)> {
    use Family::*;
    let name = name.trim().to_lowercase();
    if let Ok(i) = SHIP_GUNS.binary_search_by(|g| g.0.cmp(name.as_str())) {
        let g = SHIP_GUNS[i];
        return Some((g.1, g.2, g.3));
    }
    // The game gives a ship's gun as class and number, like "KLWE_LaserRepeater_S5_1010359210049".
    let size = name.split('_').find_map(|p| p.strip_prefix('s')?.parse::<u8>().ok().filter(|n| (1..=10).contains(n))).unwrap_or(3);
    let flat: String = name.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    [
        ("massdriver", MassDriver, 40),
        ("tachyon", Tachyon, 60),
        ("distortion", Distortion, 300),
        ("neutron", Neutron, 200),
        ("plasma", Plasma, 80),
        ("scattergun", BallisticScatter, 60),
        ("gatling", BallisticGatling, 1000),
        ("laserrepeater", LaserRepeater, 600),
        ("repeater", BallisticRepeater, 500),
        ("lasercannon", LaserCannon, 150),
        ("cannon", BallisticCannon, 100),
        ("rocket", Rocket, 60),
    ]
    .into_iter()
    .find_map(|(word, family, rpm)| flat.contains(word).then_some((family, rpm, size)))
}

#[cfg(test)]
mod by_class {
    #[test]
    fn a_ships_gun_by_its_class() {
        let (family, _, size) = super::look_up("KLWE_LaserRepeater_S5_1010359210049").unwrap();
        assert_eq!((family, size), (super::Family::LaserRepeater, 5));
    }
}

/// A gun that fires again and again while held.
fn repeats(rest: (u8, u8, u8), rpm: u16, shake: u8, shot: Push, crackle: bool) -> Feel {
    let rate = (f64::from(rpm) / 60.0).clamp(0.8, 20.0);
    let e = Effect::Break { from: rest.0, to: rest.1, force: rest.2 };
    // Slow guns let each shot be a shot; fast ones shake the finger.
    let pulled = if rate < 5.0 { e } else { Effect::Shake { from: 2, force: shake, hz: rate as u8 } };
    Feel { rest: e, pulled, at: rest.1 * 25, beat: Some((shot, rate)), crackle, ..LOOSE }
}

/// Holds, builds up and lets go.
fn charged(secs: f32, kick: Push) -> Feel {
    let at = |force| Effect::Resist { from: 2, force };
    Feel { rest: at(3), pulled: at(8), at: 60, kick: Some(kick), charge: secs, buzz: true, ..LOOSE }
}

/// The trigger for a ship gun.
pub fn ship(family: Family, rpm: u16, size: u8) -> Feel {
    use Family::*;
    let s = f32::from(size.clamp(1, 8));
    let up = |a: f32, per: f32| (a + per * s).min(1.0);
    match family {
        LaserRepeater => repeats((2, 3, 2), rpm, 3, push(0.03, up(0.25, 0.04), 0.03), false),
        LaserCannon => repeats((3, 6, 5), rpm, 4, push(up(0.15, 0.07), 0.55, 0.08), false),
        LaserScatter => repeats((3, 5, 5), rpm, 4, push(0.30, 0.85, 0.12), false),
        BallisticRepeater => repeats((2, 4, 5), rpm, 5, push(up(0.30, 0.04), 0.30, 0.05), false),
        BallisticGatling => repeats((2, 4, 6), rpm, 7, push(up(0.30, 0.05), 0.35, 0.04), false),
        BallisticCannon => repeats((3, 7, 8), rpm, 6, push(up(0.45, 0.09), 0.40, 0.14), false),
        BallisticScatter => repeats((3, 5, 7), rpm, 6, push(0.95, 0.60, 0.14), false),
        Distortion => repeats((2, 4, 2), rpm, 3, push(0.0, up(0.30, 0.05), 0.05), true),
        Neutron => repeats((2, 5, 4), rpm, 4, push(up(0.20, 0.05), up(0.20, 0.05), 0.09), false),
        Plasma => repeats((3, 6, 5), rpm, 4, push(up(0.30, 0.08), 0.45, 0.12), true),
        Tachyon => charged(1.0 + 0.1 * s, push(up(0.3, 0.05), 1.0, 0.10)),
        MassDriver => charged(0.8 + 0.25 * s, push(1.0, up(0.4, 0.07), 0.25)),
        Rocket => repeats((3, 6, 5), rpm, 4, push(0.65, 0.50, 0.25), false),
        Beam => beam(2, 4, 4, 50, push(0.20, 0.20, 0.25)),
        Emp => charged(3.0, push(1.0, 1.0, 0.45)),
    }
}

/// Bigger guns hit longer in the hand, small ones are short and quick.
fn sized(mut f: Feel, size: u8) -> Feel {
    let by = 0.75 + 0.1 * f64::from(size.clamp(1, 8));
    let long = |p: Push| push(p.heavy, p.light, p.secs * by);
    f.kick = f.kick.map(long);
    f.beat = f.beat.map(|(p, r)| (long(p), r));
    f
}

/// The gun of the chosen group that is felt: the heaviest one known.
pub fn chosen(weapons: &[Weapon]) -> Option<&Weapon> {
    weapons
        .iter()
        .filter(|w| w.powered && w.selected)
        .filter_map(|w| look_up(&w.name).map(|g| (w, g)))
        .max_by_key(|(_, g)| (g.0.weight(), g.2))
        .map(|(w, _)| w)
}

/// The feel of the group the pilot has chosen, by its heaviest gun. `None` if the game marks no
/// group or names no gun that is known: then the app does not guess, and the plain gun feel stays.
pub fn of_ship(weapons: &[Weapon]) -> Option<Feel> {
    let (family, rpm, size) = look_up(&chosen(weapons)?.name)?;
    Some(sized(ship(family, rpm, size), size))
}

/// What the table knows of a class: paints are of the gun they are on.
fn fps(class: &str) -> Option<(u16, f32, bool)> {
    let key = class.to_ascii_lowercase().split('_').take(4).collect::<Vec<_>>().join("_");
    FPS_GUNS.binary_search_by(|g| g.0.cmp(key.as_str())).ok().map(|i| (FPS_GUNS[i].1, FPS_GUNS[i].2, FPS_GUNS[i].3))
}

/// R2 for what is in the hand: its kind, and for a gun what it shoots and how fast.
pub fn held(held: &Held) -> Feel {
    if let Some(modes) = crate::arms::modes(&held.class) {
        return modes[usize::from(held.mode) % modes.len()].1;
    }
    let mut f = feel::hand(held.kind);
    if !held.kind.is_gun() {
        return f;
    }
    let class = held.class.to_ascii_lowercase();
    let parts: Vec<&str> = class.split('_').collect();
    let energy = parts.get(2) == Some(&"energy");
    if held.kind == Kind::Gun && parts.get(1) == Some(&"crossbow") {
        // A long stiff draw, and the string's snap.
        return Feel { rest: Effect::Resist { from: 2, force: 7 }, pulled: Effect::Off, at: 180, kick: Some(push(0.2, 1.0, 0.06)), ..LOOSE };
    }
    let known = fps(&class);
    if let Some((_, _, true)) = known {
        return beam(1, 3, 4, 60, push(0.02, 0.28, 0.25));
    }
    if let Some((_, charge, _)) = known.filter(|k| k.1 > 0.0) {
        let kick = match (held.kind, energy) {
            (Kind::Shotgun, _) => push(0.8, 0.9, 0.16),
            (_, true) => push(0.3, 1.0, 0.12),
            (_, false) => push(1.0, 0.7, 0.20),
        };
        return charged(charge, kick);
    }
    // The rate of the very gun, for those that fire on.
    if let (Some((rpm, _, _)), Some((shot, _))) = (known.filter(|k| k.0 >= 300), f.beat) {
        let rate = (f64::from(rpm) / 60.0).clamp(5.0, 20.0);
        f.beat = Some((shot, rate));
        if let Effect::Shake { from, force, .. } = f.pulled {
            f.pulled = Effect::Shake { from, force, hz: rate as u8 };
        }
    }
    if energy {
        // No powder: softer on the finger, sharp and thin in the hand.
        let thin = |p: Push| push(p.heavy * 0.25, (p.light * 1.3 + p.heavy * 0.3).min(1.0), p.secs * 0.8);
        let soft = |e: Effect| match e {
            Effect::Break { from, to, force } => Effect::Break { from, to, force: force.saturating_sub(2).max(1) },
            Effect::Shake { from, force, hz } => Effect::Shake { from, force: force.saturating_sub(1).max(1), hz: hz.saturating_mul(3) },
            e => e,
        };
        f.rest = soft(f.rest);
        f.pulled = soft(f.pulled);
        f.kick = f.kick.map(thin);
        f.beat = f.beat.map(|(p, r)| (thin(p), r));
        // Arc and distortion guns spit unevenly.
        f.crackle = matches!(parts.first(), Some(&"lbco" | &"volt"));
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gun(class: &str, kind: Kind) -> Feel {
        held(&Held { kind, class: class.into(), ..Held::empty() })
    }

    #[test]
    fn guns_differ_by_what_they_shoot() {
        assert!(SHIP_GUNS.windows(2).all(|w| w[0].0 < w[1].0), "the table must be sorted");
        assert!(FPS_GUNS.windows(2).all(|w| w[0].0 < w[1].0), "the table must be sorted");
        assert_ne!(gun("klwe_rifle_energy_01", Kind::Rifle), gun("behr_rifle_ballistic_01", Kind::Rifle));
        assert!(gun("klwe_sniper_energy_01", Kind::Sniper).charge > 0.0);
        assert!(gun("volt_smg_energy_01", Kind::Smg).kick.is_none());
        assert_eq!(gun("behr_sniper_ballistic_01_tint02", Kind::Sniper), gun("behr_sniper_ballistic_01", Kind::Sniper));
        assert_eq!(look_up("CF-227 Badger Laser Repeater").map(|g| g.0), Some(Family::LaserRepeater));
        assert_eq!(look_up("Some New Gatling").map(|g| g.0), Some(Family::BallisticGatling));
        let w = |name: &str, selected| Weapon { name: name.into(), powered: true, selected };
        let both = [w("X Laser Repeater", false), w("Y Ballistic Cannon", false)];
        assert_eq!(of_ship(&both), None, "no group chosen: nothing is guessed");
        let chosen = [w("X Laser Repeater", true), w("Y Ballistic Cannon", false)];
        assert_eq!(of_ship(&chosen), Some(sized(ship(Family::LaserRepeater, 600, 3), 3)));
        assert_eq!(of_ship(&[]), None);
        // Every gun of the game's data makes a feel.
        for g in SHIP_GUNS {
            let _ = ship(g.1, g.2, g.3);
        }
    }
}
