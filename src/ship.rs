//! What a ship feels like: its kind sets the base, its maker the character.

use crate::feel::{push, Push};
use crate::tables::SHIPS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Snub,
    LightFighter,
    HeavyFighter,
    Racer,
    Civilian,
    Gunship,
    Hauler,
    Capital,
    Industrial,
    Rover,
    Armour,
    Hover,
    Exosuit,
}

impl Category {
    pub fn name(self) -> &'static str {
        use Category::*;
        match self {
            Snub => "snub",
            LightFighter => "light fighter",
            HeavyFighter => "heavy fighter",
            Racer => "racer",
            Civilian => "civilian",
            Gunship => "gunship",
            Hauler => "hauler",
            Capital => "capital ship",
            Industrial => "mining / salvage ship",
            Rover => "ground vehicle",
            Armour => "tank",
            Hover => "hover bike",
            Exosuit => "exosuit",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub category: Category,
    /// The triggers at rest in flight or on the road: from where, how hard.
    pub r2: (u8, u8),
    pub l2: (u8, u8),
    /// The engines' hum.
    pub engine: crate::hum::Engine,
    pub boost_kick: Push,
    /// Heavy and light motor while boosting.
    pub boost_hum: (f32, f32),
    /// Scales the thump of gear and touchdown.
    pub weight: f32,
    /// How uneven it runs, 0 to 1.
    pub rattle: f32,
}

fn base(c: Category) -> Profile {
    use Category::*;
    // r2, l2, boost kick (heavy, light, secs), boost hum, weight
    let (r2, l2, k, hum, weight) = match c {
        Snub => ((3, 1), (3, 1), (0.10, 0.50, 0.15), (0.05, 0.16), 0.5),
        LightFighter => ((3, 2), (2, 2), (0.35, 0.55, 0.20), (0.10, 0.16), 0.7),
        HeavyFighter => ((2, 3), (2, 3), (0.60, 0.40, 0.30), (0.20, 0.10), 1.0),
        Racer => ((4, 1), (3, 1), (0.30, 0.80, 0.18), (0.06, 0.28), 0.6),
        Civilian => ((3, 2), (3, 2), (0.30, 0.30, 0.35), (0.12, 0.08), 0.8),
        Gunship => ((2, 4), (2, 3), (0.70, 0.30, 0.40), (0.26, 0.08), 1.2),
        Hauler => ((1, 5), (1, 4), (0.70, 0.15, 0.70), (0.30, 0.04), 1.5),
        Capital => ((1, 6), (1, 5), (0.80, 0.05, 1.00), (0.32, 0.02), 1.8),
        Industrial => ((2, 4), (2, 3), (0.50, 0.25, 0.45), (0.20, 0.12), 1.3),
        Rover => ((2, 2), (2, 4), (0.40, 0.20, 0.20), (0.18, 0.10), 1.0),
        Armour => ((1, 5), (1, 5), (0.70, 0.10, 0.35), (0.30, 0.05), 1.6),
        Hover => ((3, 1), (3, 2), (0.20, 0.60, 0.20), (0.04, 0.20), 0.6),
        Exosuit => ((2, 3), (2, 3), (0.40, 0.10, 0.20), (0.15, 0.05), 1.2),
    };
    Profile {
        category: c,
        r2,
        l2,
        engine: crate::hum::engine("", c),
        boost_kick: push(k.0, k.1, k.2),
        boost_hum: hum,
        weight,
        rattle: 0.0,
    }
}

/// The kind of a ship by its class name; paints and editions count as what they are of.
pub fn category(class: &str, ground: bool) -> Category {
    let mut name = class.to_ascii_lowercase();
    loop {
        match SHIPS.binary_search_by(|(n, _)| (*n).cmp(name.as_str())) {
            Ok(i) => return SHIPS[i].1,
            // Some are in the table only by an edition's name: that one's kind, then.
            Err(i) => {
                if let Some((n, kind)) = SHIPS.get(i).filter(|_| name.contains('_')) {
                    if n.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with('_')) {
                        return *kind;
                    }
                }
            }
        }
        match name.rfind('_') {
            Some(at) => name.truncate(at),
            None => return if ground { Category::Rover } else { Category::Civilian },
        }
    }
}

/// Craft that carry no shields.
pub fn unshielded(class: &str) -> bool {
    class.to_ascii_lowercase().split('_').any(|p| ["nox", "dragonfly", "ptv", "utv", "stv", "mule", "roc", "pelican", "raptor"].contains(&p))
}

pub fn profile(class: &str, ground: bool) -> Profile {
    let mut p = base(category(class, ground));
    let maker = class.split('_').next().unwrap_or("").to_ascii_lowercase();
    // (heavy, light, trigger force, rattle)
    let (heavy, light, force, rattle) = match maker.as_str() {
        "aegs" => (1.15, 1.0, 1, 0.0),
        "anvl" => (1.3, 0.85, 1, 0.0),
        "drak" => (1.15, 1.2, 0, 0.6),
        "orig" => (0.7, 0.6, -1, 0.0),
        "crus" => (1.1, 0.7, 0, 0.0),
        "misc" => (1.1, 1.1, 0, 0.1),
        "mrai" => (0.7, 1.4, 0, 0.0),
        "krig" => (0.6, 1.3, -1, 0.0),
        "cnou" => (0.85, 1.25, 0, 0.25),
        "argo" => (1.25, 0.8, 1, 0.15),
        "grin" => (0.8, 1.3, 0, 0.2),
        "tmbl" => (1.3, 0.9, 1, 0.3),
        "espr" | "vncl" | "glsn" => (1.0, 1.1, 0, 0.45),
        "xian" | "xnaa" | "gama" | "banu" => (0.75, 0.8, -1, 0.0),
        _ => (1.0, 1.0, 0, 0.0),
    };
    let strong = |x: Push| push((x.heavy * heavy).min(1.0), (x.light * light).min(1.0), x.secs);
    let firm = |(from, f): (u8, u8)| (from, (f as i8 + force).clamp(1, 8) as u8);
    p.r2 = firm(p.r2);
    p.l2 = firm(p.l2);
    p.engine = crate::hum::engine(class, p.category);
    p.boost_kick = strong(p.boost_kick);
    p.boost_hum = (p.boost_hum.0 * heavy, p.boost_hum.1 * light);
    p.rattle = rattle;
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_are_sorted_into_their_kind() {
        assert!(SHIPS.windows(2).all(|w| w[0].0 < w[1].0), "the table must be sorted");
        for (class, kind) in [
            ("AEGS_Gladius", Category::LightFighter),
            ("ANVL_Hornet_F7C_Mk2", Category::HeavyFighter),
            ("DRAK_Cutlass_Black", Category::Gunship),
            ("DRAK_Cutlass_Black_Some_New_Paint", Category::Gunship),
            ("MISC_Prospector", Category::Industrial),
            ("RSI_Polaris", Category::Capital),
            ("AEGS_Hammerhead", Category::Capital),
            ("Unknown_Thing", Category::Civilian),
        ] {
            assert_eq!(category(class, false), kind, "{class}");
        }
        assert_eq!(category("Unknown_Thing", true), Category::Rover);
        assert_ne!(profile("ORIG_300i", false).engine, profile("DRAK_Cutter", false).engine);
    }
}
