//! What is known of each craft beforehand: how large it looks to a radar, how loud its systems are, how fast it is and
//! how far its quantum tank reaches. Facts read out of the game's files by the StarCitizenWiki project; the game itself
//! does not tell them while you fly.

use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq)]
pub struct Craft {
    pub class: &'static str,
    /// The cross section from the side, the front and the top.
    pub cross: [f32; 3],
    pub infrared: f32,
    pub electric: f32,
    /// Of the electric part: shields, radar, power plant, coolers, life support, guns.
    pub parts: [f32; 6],
    /// Metres a second: in combat, boosted, and at the most.
    pub speeds: [f32; 3],
    /// How far a full quantum tank goes, in metres.
    pub range: f64,
}

static ALL: OnceLock<Vec<Craft>> = OnceLock::new();

pub fn all() -> &'static [Craft] {
    ALL.get_or_init(|| {
        let line = |l: &'static str| {
            let mut words = l.split('\t');
            let class = words.next()?;
            let n: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
            (n.len() == 15).then(|| Craft {
                class, cross: [n[0], n[1], n[2]], infrared: n[3], electric: n[4], parts: [n[5], n[6], n[7], n[8], n[9], n[10]], speeds: [n[11], n[12], n[13]], range: f64::from(n[14]) * 1e6,
            })
        };
        include_str!("crafts.tsv").lines().filter(|l| !l.starts_with('#')).filter_map(line).collect()
    })
}

/// A special edition goes by the craft it is made from.
pub fn of(class: &str) -> Option<&'static Craft> {
    all().iter().filter(|c| class == c.class || class.starts_with(c.class) && class[c.class.len()..].starts_with('_')).max_by_key(|c| c.class.len())
}

/// How far off others can make you out, in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    /// Without looking for you: by your heat or your electrics, whichever is louder.
    pub quiet: f32,
    pub by_heat: bool,
    /// With a ping, from the side, the front and the top.
    pub ping: [f32; 3],
}

/// The most sensitive of the usual radars.
const EAR: f32 = 0.9;

/// Worked out from what is switched on: shields, sensors, coolers, life support, guns; `alive` is the power plant.
/// Where the power goes in between, the game does not tell, so this is an estimate.
pub fn seen(c: &Craft, runs: [bool; 5], alive: bool, thrust: f32) -> Seen {
    let off: f32 = runs.iter().zip([0, 1, 3, 4, 5]).filter(|(on, _)| !**on).map(|(_, n)| c.parts[n]).sum();
    let electric = if alive { (c.electric - off).max(0.0) } else { 0.0 };
    // Hot engines are most of the heat: at rest about half of it is left.
    let heat = if alive { c.infrared * (0.5 + 0.5 * thrust.clamp(0.0, 1.0)) } else { 0.0 };
    Seen { quiet: electric.max(heat) * EAR, by_heat: heat > electric, ping: c.cross.map(|v| v * EAR) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_special_edition_is_the_craft_it_was_made_from() {
        assert!(all().len() > 180);
        assert_eq!(of("AEGS_Gladius").unwrap().class, "AEGS_Gladius");
        assert_eq!(of("AEGS_Gladius_Collector_Stealth").unwrap().class, "AEGS_Gladius");
        assert_eq!(of("AEGS_Avenger_Titan_Renegade_X").unwrap().class, "AEGS_Avenger_Titan_Renegade");
        assert!(of("AEGS_Gladiusx").is_none() && of("").is_none());
        assert!(all().iter().all(|c| c.speeds[2] >= c.speeds[0]));
    }

    #[test]
    fn what_is_switched_off_makes_you_harder_to_find() {
        let c = of("AEGS_Gladius").unwrap();
        let loud = seen(c, [true; 5], true, 1.0);
        let calm = seen(c, [false, true, true, true, false], true, 0.0);
        let dark = seen(c, [false; 5], false, 0.0);
        assert!(loud.quiet > calm.quiet && calm.quiet > 0.0 && dark.quiet == 0.0, "{loud:?} {calm:?}");
        assert_eq!(loud.ping, dark.ping);
        assert!(loud.ping[1] < loud.ping[2]);
    }
}
