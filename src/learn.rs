//! Learn mode: press start, use a weapon, press stop, and get a draft profile for it.

use std::collections::HashMap;

#[derive(Default)]
struct Use {
    shots: Vec<(f64, f32)>,
    /// How far R2 was (0 to 255) when the first shot of each pull was heard.
    depth: Vec<u8>,
    at: u8,
}

#[derive(Default)]
pub struct Learn {
    on: bool,
    used: HashMap<(&'static str, String), Use>,
}

#[derive(Debug, PartialEq)]
pub struct Learned {
    /// "weapon" or "gun", and its row.
    pub table: &'static str,
    pub row: String,
    /// Keys to save on that row.
    pub values: Vec<(&'static str, f64)>,
    pub summary: String,
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

impl Learn {
    pub fn start(&mut self) {
        *self = Learn { on: true, ..Learn::default() };
    }

    pub fn on(&self) -> bool {
        self.on
    }

    /// A shot the game told. `at` is where the app's own shot point is, `pull` where R2 is now.
    pub fn shot(&mut self, t: f64, table: &'static str, row: String, strength: f32, at: u8, pull: u8) {
        if !self.on {
            return;
        }
        let u = self.used.entry((table, row)).or_default();
        if u.shots.last().is_none_or(|&(last, _)| t - last > 0.35) && pull > 20 {
            u.depth.push(pull);
        }
        u.shots.push((t, strength));
        u.at = at;
    }

    /// The draft for what was fired most. `None` if the game told no shot.
    pub fn stop(&mut self) -> Option<Learned> {
        self.on = false;
        let ((table, row), u) = std::mem::take(&mut self.used).into_iter().max_by_key(|(_, u)| u.shots.len())?;
        let mean = u.shots.iter().map(|s| f64::from(s.1)).sum::<f64>() / u.shots.len() as f64;
        // Stronger recoil, stronger grips.
        let strength = (10.0 * (7.0 + 6.0 * mean)).clamp(50.0, 160.0).round();
        let gaps: Vec<f64> = u.shots.windows(2).map(|w| w[1].0 - w[0].0).filter(|g| *g < 0.35).collect();
        let auto = gaps.len() >= 2;
        let mut values = vec![("strength", strength)];
        let mut summary = format!("{row}: {} shots", u.shots.len());
        if let Some(g) = median(gaps).filter(|_| auto) {
            summary += &format!(", about {:.0} a minute", 60.0 / g);
        }
        if let Some(depth) = median(u.depth.iter().map(|&d| f64::from(d)).collect()) {
            // The bump sits a little before where the shot is heard, never after.
            let bump = ((depth - 12.0 - f64::from(u.at)) / 25.0).floor().clamp(-3.0, 3.0);
            values.push(("bump", bump));
            summary += &format!(", fired by {:.0}% of the trigger", depth / 2.55);
        }
        Some(Learned { table, row, values, summary })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_from_a_burst() {
        let mut l = Learn::default();
        l.start();
        for i in 0..5 {
            l.shot(1.0 + 0.1 * f64::from(i), "weapon", "x".into(), 0.5, 125, 90);
        }
        let got = l.stop().unwrap();
        assert_eq!((got.row.as_str(), got.values.clone()), ("x", vec![("strength", 100.0), ("bump", -2.0)]));
        assert!(got.summary.contains("600 a minute"), "{}", got.summary);
        assert_eq!(l.stop(), None);
    }
}
