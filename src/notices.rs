//! What your body and the law have to say, in a few words above the HUD, and only while it matters.

use crate::snapshot::{Place, Snapshot};

/// A need is told under this much of its full gauge, until it is back over `ENOUGH`.
const LOW: f32 = 0.25;
const ENOUGH: f32 = 0.30;
/// Taking the helmet off by mistake is told a little later than doing so for a drink.
const BREATH: f64 = 2.0;
const CRIME_SHOWN: f64 = 10.0;
const NEWS: f64 = 10.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notice {
    pub text: String,
    /// The helmet is off where there is nothing to breathe.
    pub helmet: bool,
}

#[derive(Default)]
pub struct Notices {
    low: [bool; 3],
    bare_since: Option<f64>,
    crime: Option<u32>,
    crime_until: f64,
    /// The HUD shows water, food and oxygen itself: a word when one gets low, then it stands there.
    pub brief: bool,
    low_since: [f64; 3],
}

impl Notices {
    /// `helmet`: whether it is on, where the game's log has said.
    pub fn step(&mut self, t: f64, s: Option<&Snapshot>, helmet: Option<bool>) -> Option<Notice> {
        let s = s?;
        let bare = s.place != Place::Seat && s.breathable == Some(false) && helmet == Some(false);
        let since = if bare { *self.bare_since.get_or_insert(t) } else { t };
        if !bare {
            self.bare_since = None;
        }
        // Told when it goes up; going down or into another jurisdiction is no news to act on.
        if self.crime.is_some_and(|was| s.crime > was) {
            self.crime_until = t + CRIME_SHOWN;
        }
        self.crime = Some(s.crime);
        if bare && t - since >= BREATH {
            return Some(Notice { text: "Helmet off: no air".into(), helmet: true });
        }
        let mut said = Vec::new();
        if t < self.crime_until && s.crime > 0 {
            said.push(format!("CrimeStat {}", s.crime));
        }
        for (i, (name, level)) in [("Oxygen", s.oxygen), ("Water", s.thirst), ("Food", s.hunger)].into_iter().enumerate() {
            // Exactly nothing is a gauge that is not there: at zero you would not be playing.
            let level = level.filter(|l| *l > 0.0);
            let low = level.is_some_and(|l| l < if self.low[i] { ENOUGH } else { LOW });
            if low != self.low[i] {
                (self.low[i], self.low_since[i]) = (low, t);
            }
            if let Some(l) = level.filter(|_| low && !(self.brief && t - self.low_since[i] > NEWS)) {
                said.push(format!("{name} {:.0}%", l * 100.0));
            }
        }
        // Another med pen now does more harm than good.
        if s.drugs >= 2 {
            said.push("Drug level high".into());
        }
        (!said.is_empty()).then(|| Notice { text: said.join("  "), helmet: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foot() -> Snapshot {
        Snapshot { in_game: true, thirst: Some(0.8), hunger: Some(0.8), oxygen: Some(1.0), breathable: Some(true), ..Snapshot::default() }
    }

    #[test]
    fn where_the_hud_has_gauges_a_need_is_told_and_then_left_to_them() {
        let mut n = Notices { brief: true, ..Notices::default() };
        let hungry = Snapshot { hunger: Some(0.2), ..foot() };
        assert_eq!(n.step(1.0, Some(&hungry), None).unwrap().text, "Food 20%");
        assert_eq!(n.step(20.0, Some(&hungry), None), None);
        n.brief = false;
        assert!(n.step(21.0, Some(&hungry), None).is_some());
    }

    #[test]
    fn nothing_while_all_is_well() {
        let mut n = Notices::default();
        assert_eq!(n.step(0.0, None, None), None);
        assert_eq!(n.step(0.0, Some(&foot()), Some(false)), None);
        assert_eq!(n.step(9.0, Some(&Snapshot::default()), None), None, "gauges the game does not send");
        assert_eq!(n.step(9.0, Some(&Snapshot { thirst: Some(0.0), ..foot() }), None), None);
    }

    #[test]
    fn needs_do_not_flicker_at_the_line() {
        let mut n = Notices::default();
        let at = |n: &mut Notices, v| n.step(1.0, Some(&Snapshot { thirst: Some(v), ..foot() }), None).map(|n| n.text);
        assert_eq!(at(&mut n, 0.26), None);
        assert_eq!(at(&mut n, 0.24).as_deref(), Some("Water 24%"));
        assert_eq!(at(&mut n, 0.26).as_deref(), Some("Water 26%"));
        assert_eq!(at(&mut n, 0.31), None);
        assert_eq!(at(&mut n, 0.26), None);
    }

    #[test]
    fn no_helmet_in_no_air() {
        let mut n = Notices::default();
        let vacuum = Snapshot { breathable: Some(false), ..foot() };
        assert_eq!(n.step(1.0, Some(&vacuum), Some(false)), None);
        assert!(n.step(3.1, Some(&vacuum), Some(false)).unwrap().helmet);
        assert_eq!(n.step(3.2, Some(&vacuum), Some(true)), None);
        assert_eq!(n.step(3.3, Some(&vacuum), Some(false)), None, "counts afresh");
        assert_eq!(n.step(9.0, Some(&vacuum), None), None, "not known");
        assert_eq!(n.step(9.0, Some(&Snapshot { place: Place::Seat, ..vacuum }), Some(false)), None);
    }

    #[test]
    fn a_crime_is_told_for_a_while() {
        let mut n = Notices::default();
        let with = |crime| Snapshot { crime, ..foot() };
        assert_eq!(n.step(1.0, Some(&with(2)), None), None, "had it already");
        assert_eq!(n.step(2.0, Some(&with(3)), None).unwrap().text, "CrimeStat 3");
        assert_eq!(n.step(20.0, Some(&with(3)), None), None);
        assert_eq!(n.step(21.0, Some(&with(1)), None), None);
        assert_eq!(n.step(22.0, Some(&Snapshot { drugs: 2, ..with(1) }), None).unwrap().text, "Drug level high");
    }
}
