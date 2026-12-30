//! The contract you track, in one line: what is next, how far you are, and how long is left.

/// Longer objectives are cut: the line stands above the HUD.
const LONGEST: usize = 58;
const NEWS: f64 = 8.0;
/// The time left is told by itself at these many minutes.
const LEFT: [i64; 2] = [10, 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contract {
    pub title: String,
    pub objective: String,
    pub done: u32,
    pub of: u32,
    /// Milliseconds since 1970, when it has a limit.
    pub ends: Option<i64>,
}

/// Something of it is new.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Objective,
    Minutes(i64),
}

#[derive(Default)]
pub struct Line {
    was: Option<Contract>,
    up_until: f64,
    left: Option<i64>,
}

fn cut(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= LONGEST {
        return s;
    }
    let short: String = s.chars().take(LONGEST).collect();
    // At a word's end, unless that would leave too little.
    let at = short.rfind(' ').filter(|n| *n > LONGEST / 2).unwrap_or(short.len());
    format!("{}\u{2026}", short[..at].trim_end())
}

impl Contract {
    fn line(&self, now: i64) -> String {
        let what = if self.objective.is_empty() { &self.title } else { &self.objective };
        let mut line = format!("Contract: {}", cut(what));
        if self.of > 1 {
            line += &format!("  {}/{}", self.done, self.of);
        }
        if let Some(left) = self.ends.map(|e| (e - now) / 1000).filter(|s| *s >= 0) {
            line += &match left {
                s if s >= 3600 => format!("  {} h {:02} min", s / 3600, s / 60 % 60),
                // By the second only at the very end: nothing to watch before.
                s if s >= 120 => format!("  {} min", s / 60),
                s => format!("  {}:{:02}", s / 60, s % 60),
            };
        }
        line
    }
}

impl Line {
    /// `held`: you hold the button that shows it. `now` in milliseconds since 1970.
    pub fn step(&mut self, t: f64, contract: Option<&Contract>, held: bool, now: i64) -> (Option<String>, Option<News>) {
        let Some(c) = contract.filter(|c| !c.title.is_empty() || !c.objective.is_empty()) else {
            *self = Line::default();
            return (None, None);
        };
        let mut news = None;
        if self.was.as_ref() != Some(c) {
            // The first one tracked, and a new thing to do, come up by themselves.
            if self.was.as_ref().is_none_or(|w| w.objective != c.objective || w.title != c.title) {
                self.up_until = t + NEWS;
                news = self.was.is_some().then_some(News::Objective);
            }
            if self.was.as_ref().is_none_or(|w| w.ends != c.ends) {
                self.left = None;
            }
            self.was = Some(c.clone());
        }
        let left = c.ends.map(|e| (e - now) / 60_000).filter(|m| *m >= 0);
        if let (Some(before), Some(left)) = (self.left, left) {
            if let Some(m) = LEFT.into_iter().find(|m| before >= *m && left < *m) {
                self.up_until = t + NEWS;
                news = Some(News::Minutes(m));
            }
        }
        self.left = left;
        ((held || t < self.up_until).then(|| c.line(now)), news)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_up_when_new_or_asked_for() {
        let mut l = Line::default();
        let mut c = Contract { title: "Direct Delivery".into(), objective: "Deliver 3/5 boxes to Area18".into(), done: 1, of: 4, ends: Some(1_000_000 + 45 * 60_000) };
        assert_eq!(l.step(0.0, None, true, 0), (None, None));
        assert_eq!(l.step(1.0, Some(&c), false, 1_000_000), (Some("Contract: Deliver 3/5 boxes to Area18  1/4  45 min".into()), None));
        assert_eq!(l.step(20.0, Some(&c), false, 1_020_000).0, None);
        assert!(l.step(21.0, Some(&c), true, 1_021_000).0.is_some());
        // The count alone is no news; another thing to do is.
        c.done = 2;
        assert_eq!(l.step(30.0, Some(&c), false, 1_030_000), (None, None));
        c.objective = "Return to the office".into();
        assert_eq!(l.step(40.0, Some(&c), false, 1_040_000).1, Some(News::Objective));
        // Ten minutes left.
        assert_eq!(l.step(60.0, Some(&c), false, 1_000_000 + 34 * 60_000).0, None);
        assert_eq!(l.step(200.0, Some(&c), false, 1_000_000 + 35 * 60_000 + 1000).1, Some(News::Minutes(10)));
        assert!(l.step(201.0, Some(&c), false, 1_000_000 + 44 * 60_000 + 30_000).0.unwrap().ends_with("  0:30"));
    }

    #[test]
    fn a_long_one_is_cut_at_a_word() {
        let c = Contract { objective: "Collect the stolen   medical supplies from the derelict outpost near the northern pole of Daymar".into(), ..Contract::default() };
        let line = Line::default().step(0.0, Some(&c), false, 0).0.unwrap();
        assert_eq!(line, "Contract: Collect the stolen medical supplies from the derelict\u{2026}");
        let one = "x".repeat(90);
        assert!(cut(&one).chars().count() == LONGEST + 1);
        assert_eq!(Line::default().step(0.0, Some(&Contract { title: "Bounty".into(), ..Contract::default() }), false, 0).0.unwrap(), "Contract: Bounty");
    }
}
