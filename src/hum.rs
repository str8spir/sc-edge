//! A ship's engines in your palms: how heavy and how quick by its class, how it runs by its maker. It works up
//! with effort, gives way when you only cruise, and stops with the engines.

use crate::ship::Category;

/// How an engine turns over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Voice {
    /// Beat after beat, all alike.
    #[default]
    Even,
    /// Hardly a beat: one long swell into the next.
    Smooth,
    /// Two strokes, the second softer, like a heart.
    Double,
    /// Short, light and dry.
    Quick,
    /// No beat like the last, and now and then one is missed.
    Rough,
    /// Two hums that drift in and out of step.
    Drift,
}

impl Voice {
    /// By its name in the settings; `None` for the maker's own.
    pub fn named(name: &str) -> Option<Voice> {
        Some(match name {
            "even" => Voice::Even,
            "smooth" => Voice::Smooth,
            "double" => Voice::Double,
            "quick" => Voice::Quick,
            "rough" => Voice::Rough,
            "drift" => Voice::Drift,
            _ => return None,
        })
    }
}

/// Beats a second and the two motors, idling and flat out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Engine {
    pub beats: [f32; 2],
    pub idle: [f32; 2],
    pub full: [f32; 2],
    pub voice: Voice,
}

/// The class sets the weight.
fn weight(c: Category) -> Engine {
    use Category::*;
    let (beats, idle, full) = match c {
        Snub => ([6.0, 11.0], [0.03, 0.07], [0.06, 0.20]),
        LightFighter => ([5.0, 9.0], [0.05, 0.05], [0.12, 0.17]),
        HeavyFighter => ([3.6, 7.0], [0.08, 0.03], [0.19, 0.12]),
        Racer => ([7.0, 13.0], [0.04, 0.08], [0.09, 0.26]),
        Civilian => ([3.0, 6.0], [0.07, 0.02], [0.15, 0.06]),
        Gunship => ([2.6, 5.0], [0.10, 0.02], [0.23, 0.07]),
        Hauler => ([1.8, 3.6], [0.11, 0.0], [0.25, 0.04]),
        Capital => ([1.0, 2.2], [0.12, 0.0], [0.27, 0.02]),
        Industrial => ([2.4, 4.8], [0.09, 0.03], [0.21, 0.08]),
        Hover => ([6.0, 12.0], [0.04, 0.06], [0.10, 0.22]),
        Exosuit => ([3.0, 5.0], [0.05, 0.02], [0.12, 0.06]),
        Rover | Armour => ([4.0, 9.0], [0.07, 0.03], [0.18, 0.10]),
    };
    Engine { beats, idle, full, voice: Voice::Even }
}

/// The makers the settings list, by the first part of a ship's class name.
pub const MAKERS: [(&str, &str); 19] = [
    ("aegs", "Aegis"), ("anvl", "Anvil"), ("argo", "Argo"), ("banu", "Banu"), ("cnou", "Consolidated Outland"), ("crus", "Crusader"),
    ("drak", "Drake"), ("espr", "Esperia"), ("gama", "Gatac"), ("grin", "Greycat"), ("krig", "Kruger"), ("mrai", "Mirai"), ("misc", "MISC"),
    ("orig", "Origin"), ("rsi", "Roberts Space Industries"), ("tmbl", "Tumbril"), ("vncl", "Vanduul"), ("xnaa", "Aopoa"), ("glsn", "Gallenson"),
];

/// The maker sets the character: strength, speed and how it runs.
fn character(maker: &str) -> (f32, f32, Voice) {
    use Voice::*;
    match maker {
        "aegs" => (1.1, 1.0, Even),
        "anvl" => (1.2, 0.8, Double),
        "argo" => (1.1, 0.7, Double),
        "crus" => (0.95, 0.65, Smooth),
        "drak" => (1.2, 0.95, Rough),
        "orig" => (0.75, 0.85, Smooth),
        "misc" => (1.0, 0.9, Even),
        "mrai" => (0.9, 1.3, Quick),
        "krig" => (0.8, 1.4, Quick),
        "cnou" => (0.9, 1.15, Rough),
        "grin" => (0.9, 1.2, Rough),
        "tmbl" => (1.15, 0.8, Rough),
        "espr" | "vncl" | "glsn" => (1.15, 0.75, Drift),
        "xian" | "xnaa" | "gama" | "banu" => (0.8, 0.6, Drift),
        // RSI and whoever is new.
        _ => (1.0, 1.0, Even),
    }
}

pub fn maker(class: &str) -> String {
    let m = class.split('_').next().unwrap_or("").to_ascii_lowercase();
    if m == "xian" { "xnaa".into() } else { m }
}

pub fn engine(class: &str, category: Category) -> Engine {
    let (strength, speed, voice) = character(&maker(class));
    let e = weight(category);
    Engine { beats: e.beats.map(|b| b * speed), idle: e.idle.map(|v| v * strength), full: e.full.map(|v| v * strength), voice }
}

/// Your own changes on top: strength, speed and how it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub strength: f32,
    pub speed: f32,
    pub voice: Option<Voice>,
}

impl Default for Own {
    fn default() -> Self {
        Own { strength: 1.0, speed: 1.0, voice: None }
    }
}

/// What the ship is doing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Work {
    pub running: bool,
    pub landed: bool,
    /// Metres a second.
    pub speed: f32,
    /// 0 to 1.
    pub boost: f32,
    pub g: f32,
    /// How much is left of it at a steady speed, 0 to 1.
    pub cruise: f32,
}

/// Seconds at about one speed before it steps back, and how long the step takes.
const CALM: f64 = 3.0;
const FADE: f64 = 2.0;
/// So much speed gained or lost, in metres a second, and it is no longer cruising.
const CHANGE: f32 = 8.0;

#[derive(Default)]
pub struct Hum {
    last: Option<f64>,
    /// Off to running, 0 to 1.
    awake: f32,
    effort: f32,
    phase: f32,
    /// The slow one, for swells and for the second hum.
    slow: f32,
    /// This beat's own strength.
    beat: f32,
    seed: u32,
    speed: (f32, f64),
    push: f32,
    calm: f64,
    /// The speed the calm was counted from.
    held: f32,
    quiet: f32,
}

impl Hum {
    /// What cruising has left of the feel, 0 to 1: for other sounds of flight that go on and on.
    pub fn quiet_or_full(&self) -> f32 {
        if self.last.is_some() { self.quiet } else { 1.0 }
    }

    /// The two motors now, 0 to 1. Call on every turn of the loop.
    pub fn step(&mut self, t: f64, e: Engine, own: Own, w: Work) -> [f32; 2] {
        let dt = self.last.map_or(0.0, |l| t - l);
        self.last = Some(t);
        if !(0.0..0.5).contains(&dt) {
            // Another ship, or a while away: from the start.
            *self = Hum { last: Some(t), speed: (w.speed, t), seed: self.seed, beat: 1.0, held: w.speed, quiet: 1.0, ..Hum::default() };
            return [0.0; 2];
        }
        let dt32 = dt as f32;
        // How hard speed is being gained or shed, from the speed itself: it comes a few times a second.
        if t - self.speed.1 >= 0.25 {
            let gained = (w.speed - self.speed.0).abs() / (t - self.speed.1) as f32;
            self.push = (gained / 40.0).min(1.0);
            self.speed = (w.speed, t);
        }
        let working = (0.9 * w.boost).max(0.6 * self.push).max(0.5 * ((w.g - 1.5) / 5.0).clamp(0.0, 1.0));
        let to = (0.3 * (w.speed / 250.0).min(1.0) + working).min(1.0);
        let near = |now: f32, to: f32, secs: f32| now + (to - now) * (dt32 / secs).min(1.0);
        self.effort = near(self.effort, to, if to > self.effort { 0.25 } else { 0.9 });
        self.awake = (self.awake + if w.running { dt32 / 1.8 } else { -dt32 / 0.8 }).clamp(0.0, 1.0);
        if working > 0.12 || (w.speed - self.held).abs() > CHANGE {
            (self.calm, self.held) = (0.0, w.speed);
        } else {
            self.calm += dt;
        }
        // Back at once, away slowly.
        let calm = 1.0 - (1.0 - w.cruise) * ((self.calm - CALM) / FADE).clamp(0.0, 1.0) as f32;
        self.quiet = if calm > self.quiet { near(self.quiet, calm, 0.2) } else { calm };
        if self.awake <= 0.0 {
            return [0.0; 2];
        }
        let voice = own.voice.unwrap_or(e.voice);
        // Catching, it turns slowly at first; stopping, it winds down.
        let beats = (e.beats[0] + (e.beats[1] - e.beats[0]) * self.effort) * own.speed * (0.35 + 0.65 * self.awake);
        self.phase += beats * dt32;
        self.slow = (self.slow + 0.23 * dt32).fract();
        if self.phase >= 1.0 {
            self.phase = self.phase.fract();
            self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let dice = (self.seed >> 16) as f32 / 65_535.0;
            // Rougher while it catches.
            self.beat = if voice != Voice::Rough { 1.0 } else if dice < if self.awake < 1.0 { 0.4 } else { 0.1 } { 0.1 } else { 0.55 + 0.65 * dice };
        }
        let quiet = self.quiet;
        let level = |n: usize| (e.idle[n] * if w.landed { 0.75 } else { 1.0 } + (e.full[n] - e.idle[n]) * self.effort) * quiet * self.awake * own.strength;
        let wave = |p: f32| 0.5 - 0.5 * (p * std::f32::consts::TAU).cos();
        // A bump at `at`, `wide` of a beat across.
        let bump = |at: f32, wide: f32| {
            let d = (self.phase - at).abs();
            if d < wide / 2.0 { wave(0.5 + d / wide) } else { 0.0 }
        };
        let shape = match voice {
            Voice::Even => 0.25 + 0.75 * wave(self.phase),
            Voice::Smooth => 0.70 + 0.30 * wave(self.phase) * (0.6 + 0.4 * wave(self.slow)),
            Voice::Double => 0.15 + 0.85 * bump(0.25, 0.4).max(0.6 * bump(0.6, 0.35)),
            Voice::Quick => 0.15 + 0.85 * bump(0.2, 0.35),
            Voice::Rough => (0.15 + 0.85 * wave(self.phase)) * self.beat,
            Voice::Drift => 0.35 + 0.65 * (0.5 * wave(self.phase) + 0.5 * wave(self.slow)),
        };
        [level(0) * shape, level(1) * shape]
    }
}
