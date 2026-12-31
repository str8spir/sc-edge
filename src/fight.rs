//! In a fight the HUD turns over and shows only what helps there.

use crate::buttons;
use crate::hud::Panel;

/// A fight goes on this long after the last sign of one.
const AFTER: f64 = 8.0;

#[derive(Default)]
pub struct Fight {
    last: Option<f64>,
}

impl Fight {
    /// `sign`: a shot of yours, a hit, or a missile, just now.
    pub fn step(&mut self, t: f64, sign: bool, over: bool) -> bool {
        if over {
            self.last = None;
        } else if sign {
            self.last = Some(t);
        }
        self.last.is_some_and(|l| t - l < AFTER)
    }
}

/// What nobody needs while shots fly: the ways into menus, lights, doors, the camera.
const AWAY: [&str; 8] = ["triangle", "create", "options", "mute", "ps", "touchpad", "down", "right"];

/// Leaves the buttons of a fight. Not while a layer is open: that one you asked for.
pub fn trim(p: &mut Panel) {
    p.fight = true;
    if p.held != 0 {
        return;
    }
    let mut away = AWAY.iter().fold(0, |a, n| a | buttons::bit(n));
    if p.flying {
        away |= buttons::bit("left") | buttons::bit("r3");
    }
    p.chips.retain(|c| c.buttons & away == 0 || c.mark.is_some_and(|m| m.on) || p.glow.is_some_and(|g| g.0 & c.buttons != 0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::Chip;

    #[test]
    fn a_fight_ends_a_while_after_the_last_shot() {
        let mut f = Fight::default();
        assert!(!f.step(0.0, false, false));
        assert!(f.step(1.0, true, false) && f.step(8.5, false, false));
        assert!(!f.step(9.5, false, false));
        assert!(f.step(20.0, true, false) && !f.step(20.1, true, true), "in armistice there is none");
    }

    #[test]
    fn only_what_helps_stays() {
        let chip = |b: &str| Chip::new(buttons::bit(b), "", b);
        let mut p = Panel { chips: ["r2", "triangle", "square", "left", "cross"].map(chip).into(), flying: true, ..Panel::default() };
        trim(&mut p);
        assert_eq!(p.chips.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["r2", "square", "cross"]);
        let mut p = Panel { chips: vec![chip("triangle")], held: buttons::bit("l1"), ..Panel::default() };
        trim(&mut p);
        assert_eq!(p.chips.len(), 1);
    }
}
