//! The HUD that learns with you: a button you have used often enough keeps its sign and loses its words. It gets them
//! back while you touch the touchpad, and for good when you have not used it for two weeks.

use crate::hud::Panel;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// So many days without it, and you may have forgotten.
const FORGOTTEN: u64 = 14;

pub struct Knows {
    file: PathBuf,
    /// How often, and on which day last (since 1970).
    all: BTreeMap<String, (u32, u64)>,
    down: u32,
    fresh: bool,
    written: f64,
}

fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)
}

fn read(text: &str) -> BTreeMap<String, (u32, u64)> {
    text.lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, ' ');
            Some(((p.next()?.parse().ok()?, p.next()?.parse().ok()?), p.next()?.to_owned()))
        })
        .map(|(v, k)| (k, v))
        .collect()
}

impl Knows {
    pub fn new(file: PathBuf) -> Knows {
        let all = read(&std::fs::read_to_string(&file).unwrap_or_default());
        Knows { file, all, down: 0, fresh: false, written: 0.0 }
    }

    /// Counts what is pressed, and marks what you know by now if `often` says from when on.
    pub fn step(&mut self, t: f64, p: &mut Panel, often: Option<u32>) {
        let new = p.down & !self.down;
        self.down = p.down;
        let day = today();
        let place = p.badge.split(' ').next().unwrap_or("").to_owned();
        for c in &mut p.chips {
            let key = || format!("{place}|{}", c.id);
            if c.buttons != 0 && new & c.buttons != 0 && self.down & c.buttons == c.buttons {
                let e = self.all.entry(key()).or_default();
                *e = (e.0.saturating_add(1), day);
                self.fresh = true;
            }
            if let Some(often) = often {
                c.known = self.all.get(&key()).is_some_and(|(n, last)| *n >= often && day.saturating_sub(*last) < FORGOTTEN);
            }
        }
        if self.fresh && t - self.written > 30.0 {
            self.written = t;
            self.write();
        }
    }

    pub fn write(&mut self) {
        if !std::mem::take(&mut self.fresh) {
            return;
        }
        let all: String = self.all.iter().map(|(k, (n, day))| format!("{n} {day} {k}\n")).collect();
        let _ = std::fs::write(&self.file, all);
    }

    pub fn forget(&mut self) {
        self.all.clear();
        self.fresh = true;
        self.write();
    }

    pub fn known(&self, often: u32) -> usize {
        self.all.values().filter(|v| v.0 >= often).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::bit;
    use crate::hud::Chip;

    #[test]
    fn often_enough_and_it_needs_no_words() {
        let file = std::env::temp_dir().join(format!("sc-edge-knows-{}.txt", std::process::id()));
        let mut k = Knows::new(file.clone());
        let panel = |down: u32| Panel { badge: "ON FOOT".into(), down, chips: vec![Chip::new(bit("square"), "", "reload"), Chip::new(bit("l3"), "", "sprint")], ..Panel::default() };
        for n in 0..3 {
            k.step(f64::from(n), &mut panel(bit("square")), Some(3));
            k.step(f64::from(n) + 0.5, &mut panel(0), Some(3));
        }
        let mut p = panel(0);
        k.step(9.0, &mut p, Some(3));
        assert_eq!(p.chips.iter().map(|c| c.known).collect::<Vec<_>>(), [true, false]);
        k.write();
        let mut again = Knows::new(file.clone());
        assert_eq!(again.known(3), 1);
        // Long ago.
        again.all.values_mut().for_each(|v| v.1 -= FORGOTTEN);
        let mut p = panel(0);
        again.step(1.0, &mut p, Some(3));
        assert!(!p.chips[0].known);
        again.forget();
        assert_eq!(Knows::new(file.clone()).known(1), 0);
        let _ = std::fs::remove_file(file);
    }
}
