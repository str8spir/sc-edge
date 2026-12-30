//! Fine aim by tilting the pad: its turning in degrees, made steps of the mouse by the mapper.
//!
//! The pad's own axes, held flat before you: x to the right, y up, z towards you. A turn is positive
//! counter-clockwise when looked at from the axis' end, so nose up is +x and a turn to the left is +y.

/// The pad's raw turning and pull, as in its report: x, y, z each.
pub type Motion = ([i16; 3], [i16; 3]);

/// Raw steps for one degree a second; the pad goes to 2000 of them.
const PER_DEGREE: f32 = 16.4;
/// Held this still, in degrees a second, the pad is taken to lie or rest, and what it still tells is its error.
const STILL: f32 = 0.8;
/// No pad errs by more than this; a slow, even turn of yours is above it.
const ERROR: f32 = 3.0;
const REST: f64 = 0.6;
/// Below this many degrees a second a turn counts less and less, so that a held breath does not shake the aim.
const TREMBLE: f32 = 3.0;
/// The pull of L2 itself jerks the pad: the first moment of aiming does not count.
const SETTLE: f64 = 0.08;

#[derive(Clone, Debug, Default)]
pub struct Gyro {
    /// What the pad tells when it does not turn at all, in degrees a second.
    error: [f32; 3],
    mean: [f32; 3],
    still_since: f64,
    active_since: Option<f64>,
}

fn unit(v: [f32; 3]) -> Option<[f32; 3]> {
    let long = v.iter().map(|a| a * a).sum::<f32>().sqrt();
    (long > 1000.0).then(|| v.map(|a| a / long))
}

impl Gyro {
    /// Degrees turned to the right and down since the last call, `dt` seconds ago. Nothing unless `active`.
    pub fn step(&mut self, t: f64, dt: f32, motion: Option<Motion>, active: bool) -> (f32, f32) {
        let Some((turn, pull)) = motion else {
            self.active_since = None;
            return (0.0, 0.0);
        };
        let raw = turn.map(|v| f32::from(v) / PER_DEGREE);
        if !active {
            self.active_since = None;
            self.learn(t, dt, raw);
            return (0.0, 0.0);
        }
        // What you aim with is not taken for the pad's error, however slow.
        self.still_since = t;
        self.mean = raw;
        if t - *self.active_since.get_or_insert(t) < SETTLE {
            return (0.0, 0.0);
        }
        let [x, y, z] = std::array::from_fn(|i| raw[i] - self.error[i]);
        // Sideways is a turn about what is up in the room, however the pad is tilted in your hands. With a
        // little more than its due, so that a turn of the wrists alone is not weaker; never more than the turn.
        let right = match unit(pull.map(f32::from)) {
            Some(up) => {
                let up = if up[1] < -0.3 { up.map(|a| -a) } else { up };
                let about = y * up[1] + z * up[2];
                -about.signum() * (about.abs() * 1.41).min(y.hypot(z))
            }
            None => -y,
        };
        let down = -x;
        let speed = right.hypot(down);
        let share = (speed / TREMBLE).min(1.0);
        (right * share * dt, down * share * dt)
    }

    /// While the pad is still, what it tells is its error.
    fn learn(&mut self, t: f64, dt: f32, raw: [f32; 3]) {
        let near = |a: [f32; 3], b: [f32; 3], by: f32| a.iter().zip(b).all(|(a, b)| (a - b).abs() < by);
        if !near(raw, self.mean, STILL) || !near(raw, [0.0; 3], ERROR) {
            (self.mean, self.still_since) = (raw, t);
            return;
        }
        let part = (dt * 4.0).min(1.0);
        self.mean = std::array::from_fn(|i| self.mean[i] + (raw[i] - self.mean[i]) * part);
        if t - self.still_since >= REST {
            self.error = std::array::from_fn(|i| self.error[i] + (self.mean[i] - self.error[i]) * part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAT: [i16; 3] = [0, 8192, 0];

    /// Half a second of aiming at 200 looks a second, past the first moment.
    fn aim(g: &mut Gyro, turn: [f32; 3], pull: [i16; 3]) -> (f32, f32) {
        let raw = turn.map(|v| (v * PER_DEGREE).round() as i16);
        let mut sum = (0.0, 0.0);
        for i in 0..100 {
            let d = g.step(100.0 + f64::from(i) * 0.005, 0.005, Some((raw, pull)), true);
            sum = (sum.0 + d.0, sum.1 + d.1);
        }
        g.step(101.0, 0.005, Some((raw, pull)), false);
        sum
    }

    #[test]
    fn a_turn_moves_the_aim_the_same_way() {
        let mut g = Gyro::default();
        let (right, down) = aim(&mut g, [0.0, -20.0, 0.0], FLAT);
        assert!((7.5..9.0).contains(&right) && down.abs() < 0.01, "to the right: {right} {down}");
        let (right, down) = aim(&mut g, [20.0, 0.0, 0.0], FLAT);
        assert!((-9.0..-7.5).contains(&down) && right.abs() < 0.01, "nose up is aim up: {right} {down}");
    }

    #[test]
    fn a_pad_held_upright_still_turns_to_the_right() {
        // Its face towards you: what was up is now away from z, and a turn to the right is about +z.
        let (right, down) = aim(&mut Gyro::default(), [0.0, 0.0, 20.0], [0, 0, -8192]);
        assert!((7.5..9.0).contains(&right) && down.abs() < 0.01, "{right} {down}");
    }

    #[test]
    fn rolling_the_flat_pad_does_nothing() {
        let (right, down) = aim(&mut Gyro::default(), [0.0, 0.0, 30.0], FLAT);
        assert!(right.abs() < 0.01 && down.abs() < 0.01, "{right} {down}");
    }

    #[test]
    fn a_lying_pads_error_is_learnt_and_taken_off() {
        let mut g = Gyro::default();
        let off = [20i16, -16, 10];
        let wander = |g: &mut Gyro, from: f64| {
            let mut sum = (0.0f32, 0.0f32);
            for i in 0..1000 {
                let d = g.step(from + f64::from(i) * 0.005, 0.005, Some((off, FLAT)), true);
                sum = (sum.0 + d.0, sum.1 + d.1);
            }
            sum.0.hypot(sum.1)
        };
        let before = wander(&mut g, 0.0);
        for i in 0..1000 {
            g.step(10.0 + f64::from(i) * 0.005, 0.005, Some((off, FLAT)), false);
        }
        let after = wander(&mut g, 20.0);
        assert!(before > 1.0 && after < 0.02, "{before} then {after}");
    }

    #[test]
    fn a_slow_even_turn_of_yours_is_not_taken_for_an_error() {
        let mut g = Gyro::default();
        for i in 0..1000 {
            g.step(f64::from(i) * 0.005, 0.005, Some(([0, (6.0 * PER_DEGREE) as i16, 0], FLAT)), false);
        }
        assert_eq!(g.error, [0.0; 3]);
    }

    #[test]
    fn nothing_moves_in_the_first_moment_or_without_a_reading() {
        let mut g = Gyro::default();
        assert_eq!(g.step(0.0, 0.005, Some(([0, 5000, 0], FLAT)), true), (0.0, 0.0));
        assert_eq!(g.step(0.05, 0.005, Some(([0, 5000, 0], FLAT)), true), (0.0, 0.0));
        assert!(g.step(0.10, 0.005, Some(([0, 5000, 0], FLAT)), true).0 < 0.0);
        assert_eq!(g.step(0.11, 0.005, None, true), (0.0, 0.0));
    }
}
