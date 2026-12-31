//! One beat for everything that pulses: calm it goes once a second, in danger faster. Off, each thing keeps its own.

use std::sync::Mutex;
use std::time::Instant;

struct Beat {
    on: bool,
    /// Beats a second now, where that is going, and how many there were.
    rate: f32,
    to: f32,
    at: f64,
    since: Option<Instant>,
}

static BEAT: Mutex<Beat> = Mutex::new(Beat { on: false, rate: 1.0, to: 1.0, at: 0.0, since: None });

/// `danger` from 0 to 1. Never more than two a second: that is safe for every eye.
pub fn set(on: bool, danger: f32) {
    let mut b = BEAT.lock().unwrap_or_else(|e| e.into_inner());
    b.on = on;
    b.to = 1.0 + 0.9 * danger.clamp(0.0, 1.0);
}

fn go(b: &mut Beat) -> f64 {
    let secs = b.since.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32()).min(1.0);
    b.rate += (b.to - b.rate) * (secs * 1.5).min(1.0);
    b.at += f64::from(b.rate * secs);
    b.at
}

/// Where a pulse stands, 0 to 1: the shared one, or `own`, which counts beats by itself.
pub fn of(own: f32) -> f32 {
    let mut b = BEAT.lock().unwrap_or_else(|e| e.into_inner());
    if b.on { go(&mut b).fract() as f32 } else { own.fract() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_own_until_shared() {
        assert_eq!(of(3.25), 0.25);
        let mut b = Beat { on: true, rate: 1.0, to: 1.9, at: 0.0, since: None };
        go(&mut b);
        b.since = Instant::now().checked_sub(std::time::Duration::from_millis(500));
        let at = go(&mut b);
        assert!((0.5..1.0).contains(&at) && b.rate > 1.5 && b.rate <= 1.9, "{at} {}", b.rate);
    }
}
