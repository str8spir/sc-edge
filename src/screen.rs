//! Draws the HUD on a thread of its own, for the screen and for the headset, so that no design, finish or change
//! can hold up a button. With nothing new, and nothing on its way, it sleeps.

use crate::draw::change::{bend, Change, Finish};
use crate::draw::liquid::{self, Level, Wave};
use crate::draw::things::{self, Flight, Which, BOOT};
use crate::draw::{self, Design, Fonts, Parts, Picture, Shown};
use crate::headset::Headset;
use crate::hud::{Chip, Panel, Tone};
use crate::overlay::{self, Stand};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// How the HUD is drawn, beside what is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct How {
    pub scale: f32,
    /// How wide the screen is, in the design's own units: only the rails need to know.
    pub span: f32,
    /// In parts that stand by themselves.
    pub split: bool,
    /// Which of the parts are shown then.
    pub parts: [bool; 4],
    pub change: Change,
    pub finish: Finish,
    /// How far a visor's curve lifts both ends, 0 to 1.
    pub curve: f32,
    /// While the layout is being edited every part is up, with its edges to take hold of.
    pub editing: bool,
    /// The scale for the headset, while there is one.
    pub headset: Option<f32>,
    /// The headset has the helmet's visor now, which takes the HUD in its parts.
    pub visor: bool,
    /// After so many seconds with nothing new it thins out to this much of itself; `None`: never.
    pub rest: Option<(f32, f32)>,
    /// In a ship's seat it starts up like the ship does, and folds to a line as you get up.
    pub boot: bool,
    /// What the dials hold sloshes about.
    pub slosh: bool,
    /// It fills the rim of the dials only.
    pub rim: bool,
    /// Which parts are broken, because what they stand for on the ship is.
    pub broken: [bool; 4],
}

impl Default for How {
    fn default() -> Self {
        How { scale: 1.0, span: draw::WIDTH, split: false, parts: [true; 4], change: Change::Fade, finish: Finish::Solid, curve: 0.0, editing: false, headset: None, visor: false, rest: None, boot: false, slosh: true, rim: false, broken: [false; 4] }
    }
}

/// How a design stands on the screen, in one piece or taken apart.
pub fn stand(design: Design, split: bool) -> Stand {
    match design {
        Design::Rails => Stand::Rails,
        _ if !split || !design.splits() => Stand::Whole,
        Design::Line => Stand::Line,
        _ => Stand::Apart,
    }
}

#[derive(Default)]
struct Mail {
    fonts: Option<Fonts>,
    how: Option<How>,
    panel: Option<Option<Panel>>,
}

#[derive(Clone)]
pub struct Screen(Arc<(Mutex<Mail>, Condvar)>);

impl Screen {
    /// `windows` in the order of `draw::PARTS`.
    pub fn start(fonts: Fonts, windows: [Shown; 4], headset: Headset) -> Screen {
        let me = Screen(Arc::default());
        let it = me.clone();
        std::thread::spawn(move || {
            let mut still = Still { fonts, how: How::default(), panel: None, strip: None, shown: Default::default(), going: None, rest: Rest::default(), alarm: Alarm::default(), lift: (0, false), tanks: Tanks::default(), visor: None, sent: None, cracks: [0.0; 4], cracked: Instant::now() };
            loop {
                let mail = it.wait(still.due());
                still.step(mail, &windows, &headset);
            }
        });
        me
    }

    /// Another design, maker, size of words, or look.
    pub fn fonts(&self, fonts: Fonts) {
        self.post(|m| m.fonts = Some(fonts));
    }

    pub fn how(&self, how: How) {
        self.post(|m| m.how = Some(how));
    }

    /// What is in it now; `None` hides it.
    pub fn show(&self, panel: Option<Panel>) {
        self.post(|m| m.panel = Some(panel));
    }

    fn post(&self, write: impl FnOnce(&mut Mail)) {
        write(&mut self.0 .0.lock().unwrap_or_else(|e| e.into_inner()));
        self.0 .1.notify_one();
    }

    fn wait(&self, most: Option<Duration>) -> Mail {
        let empty = |m: &mut Mail| m.fonts.is_none() && m.how.is_none() && m.panel.is_none();
        let held = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        let mut held = match most {
            Some(time) => self.0 .1.wait_timeout_while(held, time, empty).map_or_else(|e| e.into_inner().0, |g| g.0),
            None => self.0 .1.wait_while(held, empty).unwrap_or_else(|e| e.into_inner()),
        };
        std::mem::take(&mut *held)
    }
}

/// What is up now, and what is on its way.
struct Still {
    fonts: Fonts,
    how: How,
    panel: Option<Panel>,
    /// The panel as last drawn, without what comes up above it.
    strip: Option<Panel>,
    shown: Parts,
    going: Option<Going>,
    rest: Rest,
    alarm: Alarm,
    /// How far up what comes up above the HUD stands, and whether that was told while a missile is coming.
    lift: (i32, bool),
    tanks: Tanks,
    /// The parts for the visor before anything is poured in, and when they were last sent.
    visor: Option<Parts>,
    sent: Option<Instant>,
    /// How broken each part is, 0 to 1, and when that last moved on.
    cracks: [f32; 4],
    cracked: Instant,
}

/// What the dials hold.
#[derive(Default)]
struct Tanks {
    names: [Option<&'static str>; 2],
    levels: [Level; 2],
    wave: Wave,
    /// When it last moved on.
    at: Option<Instant>,
}

impl Tanks {
    /// Moves on to now, towards what the panel says.
    fn step(&mut self, of: &[Option<(&'static str, u8)>; 2], slosh: bool) {
        let secs = self.at.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32().min(0.2));
        let names = of.map(|t| t.map(|t| t.0));
        for (n, name) in names.iter().enumerate() {
            if *name != self.names[n] {
                // Another tank fills up anew.
                self.levels[n] = Level::default();
            }
        }
        self.names = names;
        for (l, t) in self.levels.iter_mut().zip(of) {
            l.step(secs, t.map_or(0.0, |t| f32::from(t.1) / 100.0));
        }
        if slosh {
            self.wave.step(secs);
        }
    }

    /// How long until the next picture of them.
    fn due(&self, of: &[Option<(&'static str, u8)>; 2]) -> Duration {
        let fills = self.levels.iter().zip(of).any(|(l, t)| t.is_some_and(|t| l.moves(f32::from(t.1) / 100.0)));
        Duration::from_millis(if fills || self.wave.lively() { 33 } else { 90 })
    }
}

/// Thinner than this nobody sees them move.
const SEEN: f32 = 0.3;

/// How the HUD goes over from one picture to the next.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Layer(Change),
    /// A ship's seat, just taken.
    Boot,
    /// Left again.
    Fold,
}

impl Way {
    fn lasts(self) -> f32 {
        match self {
            Way::Layer(change) => change.lasts(),
            Way::Boot => BOOT,
            Way::Fold => Change::Unfold.lasts(),
        }
    }
}

struct Going {
    old: Parts,
    since: Instant,
    way: Way,
    /// Both pictures of each part taken apart, for the ways that need it; made anew when the new one changes.
    flights: [Option<Flight>; 4],
    /// The buttons that were down already as it began: any other one ends a ship's start.
    down: u32,
}

/// A missile fades the HUD away under the one large button, and then it comes back in stages.
#[derive(Default)]
struct Alarm {
    on: Option<Instant>,
    off: Option<Instant>,
}

/// What is left of the HUD meanwhile, and how long all of it takes to come back.
const UNDER: f32 = 0.12;
const STAGES: f32 = 1.2;

impl Alarm {
    fn set(&mut self, on: bool) {
        match (on, self.on) {
            (true, None) => *self = Alarm { on: Some(Instant::now()), off: None },
            (false, Some(_)) => *self = Alarm { on: None, off: Some(Instant::now()) },
            _ => {}
        }
        if self.off.is_some_and(|t| t.elapsed().as_secs_f32() >= STAGES) {
            self.off = None;
        }
    }

    fn moves(&self) -> bool {
        self.off.is_some() || self.on.is_some_and(|t| t.elapsed().as_secs_f32() < 0.25)
    }

    /// How much there is `far` from the middle, 0 to 1: it comes back from there outwards.
    fn level(&self, far: f32) -> f32 {
        let k = |t: Instant, from: f32, long: f32| ((t.elapsed().as_secs_f32() - from) / long).clamp(0.0, 1.0);
        match (self.on, self.off) {
            (Some(t), _) => 1.0 - (1.0 - UNDER) * k(t, 0.0, 0.2),
            (_, Some(t)) => UNDER + (1.0 - UNDER) * k(t, far * (STAGES - 0.4), 0.4),
            _ => 1.0,
        }
    }

    /// Whether the large button is up, or still on its way out.
    fn low(&self) -> bool {
        self.on.is_some() || self.off.is_some_and(|t| t.elapsed().as_secs_f32() < 0.3)
    }
}

/// How quickly it comes back, and how slowly it goes.
const BACK: f32 = 0.10;
const AWAY: f32 = 0.9;

/// The HUD thinning out while nothing happens.
struct Rest {
    /// The last thing that brought it back.
    woke: Instant,
    seen: Option<Seen>,
    /// How much of it is there now, and when that was.
    level: f32,
    at: Instant,
    /// The headset has the thin picture.
    thin: bool,
}

impl Default for Rest {
    fn default() -> Self {
        Rest { woke: Instant::now(), seen: None, level: 1.0, at: Instant::now(), thin: false }
    }
}

/// What counts as something new: the situation, a button, a mark or a count, but not a gauge that creeps.
#[derive(PartialEq)]
struct Seen {
    words: (String, String, String),
    buttons: [u32; 3],
    tiles: Vec<(u32, String, Option<crate::hud::Mark>)>,
    low: Vec<bool>,
    parts: usize,
}

impl Seen {
    fn of(p: &Panel) -> Seen {
        Seen {
            words: (p.badge.clone(), p.sub.clone(), p.status.clone()),
            buttons: [p.held, p.down, p.long],
            tiles: p.chips.iter().map(|c| (c.buttons, c.label.clone(), c.mark)).collect(),
            low: p.gauges.iter().map(|g| g.1 <= 30).collect(),
            parts: p.legend.iter().position(|t| t.active).unwrap_or(99),
        }
    }
}

impl Still {
    /// How long there is nothing to do, `None` until the next mail.
    fn due(&self) -> Option<Duration> {
        let cracks = self.cracks.iter().zip(self.how.broken).any(|(k, b)| *k != if b { 1.0 } else { 0.0 });
        if self.going.is_some() || self.alarm.moves() || cracks {
            return Some(Duration::from_millis(14));
        }
        let Some(left) = self.until_rest() else { return self.pours() };
        let to = if left.is_zero() { self.how.rest.map_or(1.0, |r| r.1) } else { 1.0 };
        if self.rest.level != to {
            return Some(Duration::from_millis(20));
        }
        [self.pours(), (!left.is_zero()).then_some(left)].into_iter().flatten().min()
    }

    /// While the dials hold something that moves: how long until its next picture.
    fn pours(&self) -> Option<Duration> {
        let p = self.strip.as_ref().filter(|_| self.how.slosh && self.rest.level > SEEN && self.alarm.on.is_none())?;
        (p.tanks.iter().any(Option::is_some) && liquid::holds(self.fonts.design)).then(|| self.tanks.due(&p.tanks))
    }

    /// Fills the dials of finished pictures.
    fn pour(&self, parts: &mut Parts, split: bool, scale: f32, rise: f32, still: bool) {
        let Some(p) = &self.panel else { return };
        let levels = if still { p.tanks.map(|t| t.map_or(0.0, |t| f32::from(t.1) / 100.0)).map(|v| (v, v)) } else { self.tanks.levels.each_ref().map(Level::now) };
        let calm = Wave::default();
        liquid::fill(parts, (self.fonts.design, self.fonts.detail, split), &p.tanks, p.soon, levels, if still { &calm } else { &self.tanks.wave }, scale, rise, (self.how.finish, self.how.rim));
    }

    /// The time left until it thins out, nothing once it does; `None` while it must not.
    fn until_rest(&self) -> Option<Duration> {
        let (after, _) = self.how.rest?;
        // What calls for you, or is being moved about, stays.
        self.panel.as_ref().filter(|p| !self.how.editing && p.glow.is_none() && p.tone != Tone::Alert)?;
        Some(Duration::from_secs_f32(after).saturating_sub(self.rest.woke.elapsed()))
    }

    /// Moves on towards how much is to be there now, and says whether that changed.
    fn breathe(&mut self) -> bool {
        let to = if self.until_rest().is_some_and(|l| l.is_zero()) { self.how.rest.map_or(1.0, |r| r.1) } else { 1.0 };
        let since = std::mem::replace(&mut self.rest.at, Instant::now()).elapsed().as_secs_f32().min(0.05);
        let was = self.rest.level;
        self.rest.level = if to < was { (was - since / AWAY).max(to) } else { (was + since / BACK).min(to) };
        self.rest.level != was
    }

    /// Moves the cracks on: they come at once and mend a little slower. True while one of them does.
    fn crack(&mut self) -> bool {
        let secs = std::mem::replace(&mut self.cracked, Instant::now()).elapsed().as_secs_f32().min(0.05);
        let was = self.cracks;
        for (k, broken) in self.cracks.iter_mut().zip(self.how.broken) {
            *k = if broken { (*k + secs / 0.16).min(1.0) } else { (*k - secs / 0.35).max(0.0) };
        }
        was != self.cracks
    }

    fn step(&mut self, mail: Mail, windows: &[Shown; 4], headset: &Headset) {
        let anew = mail.fonts.is_some() || mail.how.is_some();
        if let Some(fonts) = mail.fonts {
            self.fonts = fonts;
        }
        let was_split = stand(self.fonts.design, self.how.split);
        if let Some(how) = mail.how {
            self.how = how;
        }
        let change = self.how.change.of_maker(self.fonts.maker.map(|m| m.code()));
        let told = mail.panel.is_some();
        if let Some(panel) = mail.panel {
            self.panel = panel;
            let seen = self.panel.as_ref().map(Seen::of);
            if seen != self.rest.seen {
                (self.rest.seen, self.rest.woke) = (seen, Instant::now());
            }
        }
        if anew {
            self.rest.woke = Instant::now();
        }
        let breathed = self.breathe();
        let cracks = self.crack();
        let moved = self.alarm.moves();
        self.alarm.set(!self.how.editing && self.panel.as_ref().is_some_and(|p| p.alarm));
        let thin = self.until_rest().is_some_and(|l| l.is_zero());
        if let Some(scale) = self.how.headset.filter(|_| told || anew || thin != self.rest.thin) {
            self.rest.thin = thin;
            let left = if thin { self.how.rest.map_or(1.0, |r| r.1) } else { 1.0 };
            self.visor = None;
            if self.how.visor {
                self.visor = self.panel.as_ref().map(|p| draw::on_screen(&self.fonts, &in_headset(p), scale, draw::WIDTH, self.fonts.design != Design::Rails).map(|p| p.map(|p| thinner(self.how.finish.put(p, scale), left))));
                self.sent = None;
                if self.visor.is_none() {
                    headset.parts(Parts::default());
                }
            }
            let strip = self.panel.as_ref().filter(|_| !self.how.visor).map(|p| {
                let mut parts = [Some(draw::strip(&self.fonts, &in_headset(p), scale)), None, None, None];
                self.pour(&mut parts, false, scale, 0.0, true);
                thinner(parts[0].take().unwrap_or_default(), left)
            });
            headset.strip(strip, draw::WIDTH * scale);
        }
        self.wrap(headset);
        // What comes up above the HUD, and its pulse, is a window of its own.
        let strip = self.panel.as_ref().map(|p| Panel { pops: Vec::new(), steps: None, bars: Vec::new(), beat: true, ..p.clone() });
        if anew || told && strip != self.strip {
            let what = |p: &Option<Panel>| p.as_ref().map(|p| (p.badge.clone(), p.held));
            let new = self.draw(strip.as_ref());
            let middle = |p: &Parts| p.iter().any(Option::is_some);
            // Another mode or layer goes over from one to the other; a mark or a count changes at once.
            let goes = what(&strip) != what(&self.strip) && middle(&self.shown) && middle(&new) && was_split == stand(self.fonts.design, self.how.split);
            let seat = |p: &Option<Panel>| p.as_ref().and_then(|p| p.boot.as_ref()).map(|b| b.number);
            let flying = |p: &Option<Panel>| p.as_ref().is_some_and(|p| p.flying);
            let way = if self.how.boot && middle(&new) && seat(&strip).is_some() && seat(&strip) != seat(&self.strip) {
                Some(Way::Boot)
            } else if self.how.boot && goes && flying(&self.strip) && !flying(&strip) {
                Some(Way::Fold)
            } else {
                Some(Way::Layer(change)).filter(|_| goes && change != Change::Still)
            };
            // Into a fight and out of it the whole HUD turns over.
            let turned = |p: &Option<Panel>| p.as_ref().is_some_and(|p| p.fight);
            let way = if turned(&strip) != turned(&self.strip) && middle(&self.shown) && middle(&new) { Some(Way::Layer(Change::Flip)) } else { way };
            if let Some(way) = way.filter(|_| !self.how.editing) {
                // From what is on the screen at this moment, also halfway through another change.
                let old = self.going.take().map_or_else(|| self.shown.clone(), |g| self.between(&g));
                self.going = Some(Going { old, since: Instant::now(), way, flights: Default::default(), down: strip.as_ref().map_or(0, |p| p.down) });
            } else if !middle(&new) {
                self.going = None;
            } else if let Some(g) = &mut self.going {
                // A press now wants to see its buttons, not a show.
                let down = strip.as_ref().map_or(0, |p| p.down);
                let pressed = down & !g.down != 0;
                g.down &= down;
                if g.way == Way::Boot && pressed {
                    self.going = None;
                }
            }
            if let Some(pic) = &new[draw::MIDDLE] {
                self.lift.0 = draw::motion::lift(pic, self.how.scale);
                overlay::clear(draw::motion::clear(pic, self.how.scale));
                self.lift();
            }
            (self.shown, self.strip) = (new, strip);
            let apart = stand(self.fonts.design, self.how.split) != Stand::Whole;
            if let Some(g) = self.going.as_mut().filter(|g| matches!(g.way, Way::Boot | Way::Layer(Change::Spring))) {
                for (n, flight) in g.flights.iter_mut().enumerate() {
                    let nothing = |like: &Picture| Picture { w: like.w, h: like.h, rgba: vec![0; like.rgba.len()] };
                    *flight = self.shown[n].as_ref().map(|new| match &g.old[n] {
                        Some(old) => Flight::new(old, new, Which::of(n, apart)),
                        None => Flight::new(&nothing(new), new, Which::of(n, apart)),
                    });
                }
            }
        } else if self.going.is_none() && !breathed && !cracks && !moved && !self.alarm.moves() && self.pours().is_none() {
            return;
        }
        if self.alarm.low() != self.lift.1 {
            self.lift.1 = self.alarm.low();
            self.lift();
        }
        let whole = stand(self.fonts.design, self.how.split) == Stand::Whole;
        let mut now = match &self.going {
            Some(g) if g.since.elapsed().as_secs_f32() < g.way.lasts() => self.between(g),
            _ => {
                self.going = None;
                self.shown.clone()
            }
        };
        if let Some(tanks) = self.panel.as_ref().map(|p| p.tanks).filter(|t| t.iter().any(Option::is_some)) {
            self.tanks.step(&tanks, self.how.slosh);
            // A setup menu is a list, whatever the design.
            if self.panel.as_ref().is_some_and(draw::fits) {
                let rise = if whole && self.how.curve > 0.0 { self.how.curve * 60.0 * self.how.scale } else { 0.0 };
                self.pour(&mut now, !whole, self.how.scale, rise, false);
            }
        }
        for (n, part) in now.iter_mut().enumerate() {
            let k = if whole { self.cracks.iter().copied().fold(0.0, f32::max) } else { self.cracks[n] };
            if let Some(p) = part.as_mut().filter(|_| k > 0.0) {
                let light = self.strip.as_ref().map_or([255; 3], |p| self.fonts.maker.map_or_else(|| self.fonts.look.accent(p.accent), |m| m.colour()));
                *p = draw::moves::cracked(p, k, n as i32 * 17 + 5, light);
            }
        }
        let fades = self.alarm.on.is_some() || self.alarm.off.is_some();
        publish(windows, now, self.rest.level, fades.then_some(&self.alarm), whole);
    }

    /// Hands the visor its parts, with what the dials hold moving in them.
    fn wrap(&mut self, headset: &Headset) {
        let Some((visor, scale)) = self.visor.as_ref().zip(self.how.headset) else { return };
        let full = self.panel.as_ref().is_some_and(|p| p.tanks.iter().any(Option::is_some)) && liquid::holds(self.fonts.design) && self.panel.as_ref().is_some_and(draw::fits);
        if self.sent.is_some_and(|t| !full || t.elapsed() < Duration::from_millis(80)) {
            return;
        }
        self.sent = Some(Instant::now());
        let mut now = visor.clone();
        if full {
            self.pour(&mut now, self.fonts.design != Design::Rails, scale, 0.0, false);
        }
        headset.parts(now);
    }

    /// Under a missile the large button stands in the HUD's own place, not above it.
    fn lift(&self) {
        overlay::lift(if self.lift.1 { draw::motion::low(self.how.scale) } else { self.lift.0 });
    }

    fn between(&self, g: &Going) -> Parts {
        let t = g.since.elapsed().as_secs_f32();
        let k = t / g.way.lasts().max(0.01);
        let light = self.strip.as_ref().map_or([255; 3], |p| self.fonts.maker.map_or_else(|| self.fonts.look.accent(p.accent), |m| m.colour()));
        let check = self.strip.as_ref().and_then(|p| p.boot.as_ref()).filter(|_| g.way == Way::Boot && t < 2.3);
        // Side by side: four parts take no longer than the largest.
        std::thread::scope(|s| {
            let work: Vec<_> = g.old.iter().zip(&self.shown).zip(&g.flights).map(|((old, new), flight)| s.spawn(move || match (g.way, old, new, flight) {
                (Way::Boot, _, _, Some(flight)) => {
                    let mut pic = flight.boot(t, light);
                    if let Some((check, at)) = check.zip(flight.check_at()) {
                        let lines = self.how.finish.put(draw::checks(&self.fonts, &check.lines, t, light, self.how.scale), self.how.scale);
                        // The rails' middle is lower than the lines are: it stands on its bottom edge.
                        let more = (at.1 as usize + lines.h).saturating_sub(pic.h);
                        if more > 0 {
                            pic = Picture { w: pic.w, h: pic.h + more, rgba: [vec![0; more * pic.w * 4], pic.rgba].concat() };
                        }
                        things::lay(&mut pic, &lines, at, 1.0 - (t - 2.05).clamp(0.0, 0.2) / 0.2);
                    }
                    Some(pic)
                }
                (Way::Layer(Change::Spring), _, _, Some(flight)) => Some(flight.spring(k, light)),
                (Way::Fold, Some(old), Some(new), _) => Some(Change::Unfold.step(old, new, k, light)),
                (Way::Layer(change), Some(old), Some(new), _) => Some(change.step(old, new, k, light)),
                // A part that comes or goes with the layer does so at once.
                _ => new.clone(),
            })).collect();
            let mut done = work.into_iter().map(|w| w.join().unwrap_or(None));
            std::array::from_fn(|_| done.next().flatten())
        })
    }

    fn draw(&self, strip: Option<&Panel>) -> Parts {
        let Some(p) = strip else { return Parts::default() };
        let how = &self.how;
        let stand = stand(self.fonts.design, how.split);
        let mut all = draw::on_screen(&self.fonts, p, how.scale, how.span, how.split);
        for (n, one) in all.iter_mut().enumerate() {
            if stand != Stand::Whole && !how.parts[n] && !how.editing {
                *one = None;
            }
            *one = one.take().map(|pic| {
                let pic = how.finish.put(pic, how.scale);
                if stand == Stand::Whole && how.curve > 0.0 { bend(&pic, how.curve * 60.0 * how.scale) } else { pic }
            });
            if how.editing && (stand != Stand::Whole || n == draw::MIDDLE) {
                let name = if stand == Stand::Whole { "HUD" } else { draw::PARTS[n] };
                // The rails and the smaller designs have nothing to show in some places just now.
                *one = Some(match one.take() {
                    Some(pic) => framed(pic, how.scale),
                    None => draw::boxed(&self.fonts, &format!("{name}: drag to move, wheel to resize"), false, how.scale),
                });
            }
        }
        all
    }
}

/// A thin frame and a faint ground, so that a part can be taken hold of anywhere: where a picture has nothing at
/// all, Windows gives the mouse to what is behind it.
fn framed(mut p: Picture, scale: f32) -> Picture {
    let (w, h) = (p.w, p.h);
    let line = (1.5 * scale).round().max(1.0) as usize;
    for (n, c) in p.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (n % w, n / w);
        if x < line || y < line || x + line >= w || y + line >= h {
            c.copy_from_slice(&[236, 248, 255, 200]);
        } else if c[3] < 46 {
            c.copy_from_slice(&[40, 60, 80, 46]);
        }
    }
    p
}

/// So much of a picture, 0 to 1.
fn thinner(mut p: Picture, left: f32) -> Picture {
    if left < 1.0 {
        let k = (left.max(0.0) * 256.0) as u32;
        p.rgba.chunks_exact_mut(4).for_each(|c| c[3] = (u32::from(c[3]) * k >> 8) as u8);
    }
    p
}

/// A picture with all of the HUD coming back from its middle outwards, the right hand a little before the left.
fn staged(mut p: Picture, alarm: &Alarm) -> Picture {
    let mid = p.w as f32 / 2.0;
    let levels: Vec<u32> = (0..p.w).map(|x| {
        let far = (x as f32 - mid) / mid;
        (alarm.level((far.abs() * 1.15 + if far < 0.0 { 0.1 } else { 0.0 }).min(1.0)) * 256.0) as u32
    }).collect();
    for row in p.rgba.chunks_exact_mut(p.w * 4) {
        for (c, level) in row.chunks_exact_mut(4).zip(&levels) {
            c[3] = (u32::from(c[3]) * level >> 8) as u8;
        }
    }
    p
}

/// The headset has one picture for all: of the check list it gets the next step, as a tile like the others.
fn in_headset(p: &Panel) -> Panel {
    let mut p = p.clone();
    for (name, v, _) in std::mem::take(&mut p.bars) {
        p.pops.push(Chip::new(0, "", &format!("{name} {v}%")));
    }
    if let Some(steps) = p.steps.take() {
        if let Some((word, _)) = steps.items.iter().find(|i| !i.1) {
            let (buttons, how) = steps.by.unwrap_or_default();
            p.pops.push(Chip::new(buttons, &how, &format!("{}: {}", steps.title, word.to_lowercase())));
        }
    }
    p
}

fn publish(windows: &[Shown; 4], parts: Parts, level: f32, alarm: Option<&Alarm>, whole: bool) {
    for (n, (to, picture)) in windows.iter().zip(parts).enumerate() {
        let picture = picture.map(|p| match alarm {
            Some(alarm) if whole => staged(p, alarm),
            Some(alarm) => thinner(p, alarm.level([0.0, 0.55, 0.3, 0.9][n])),
            None => thinner(p, level),
        });
        let mut s = to.lock().unwrap_or_else(|e| e.into_inner());
        if s.1.is_some() || picture.is_some() {
            *s = (s.0 + 1, picture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DESIGNS;

    fn panel(badge: &str, held: u32) -> Panel {
        let mut m = crate::map::Mapper::new(crate::map::read(crate::map::OWN).unwrap());
        let mut hud = crate::hud::Hud::default();
        let place = crate::map::Place { context: crate::map::Context::Foot, tags: vec!["weapon"], ..Default::default() };
        let mut p = None;
        for n in 0..40 {
            let t = 1.0 + f64::from(n) * 0.02;
            m.step(t, &crate::pad::Input { buttons: held, sticks: [128; 4], ..Default::default() }, place.clone());
            p = Some(hud.step(t, held, &m, true, false));
        }
        Panel { badge: badge.into(), ..p.unwrap() }
    }

    struct Set {
        screen: Screen,
        windows: [Shown; 4],
    }

    fn set(design: Design, how: How) -> Set {
        let windows: [Shown; 4] = Default::default();
        let mut fonts = Fonts::load().unwrap();
        fonts.design = design;
        let screen = Screen::start(fonts, windows.clone(), Headset::default());
        screen.how(how);
        Set { screen, windows }
    }

    impl Set {
        fn number(&self) -> u64 {
            self.windows[0].lock().unwrap().0
        }
        fn up(&self) -> [bool; 4] {
            self.windows.each_ref().map(|w| w.lock().unwrap().1.is_some())
        }
        /// Waits until nothing has come for a while.
        fn rests(&self) -> u64 {
            let began = Instant::now();
            loop {
                let n = self.number();
                std::thread::sleep(Duration::from_millis(150));
                if self.number() == n {
                    return n;
                }
                assert!(began.elapsed() < Duration::from_secs(20), "it never rests");
            }
        }
    }

    fn strongest(s: &Set) -> u8 {
        s.windows[0].lock().unwrap().1.as_ref().map_or(0, |p| p.rgba.chunks(4).map(|c| c[3]).max().unwrap())
    }

    #[test]
    fn it_thins_out_with_nothing_new_and_a_press_brings_it_back() {
        let s = set(Design::Ring, How { scale: 0.5, change: Change::Still, rest: Some((0.5, 0.2)), ..How::default() });
        let calm = panel("ON FOOT", 0);
        s.screen.show(Some(calm.clone()));
        std::thread::sleep(Duration::from_millis(200));
        let full = strongest(&s);
        assert!(full > 200, "{full}");
        std::thread::sleep(Duration::from_millis(400));
        // A gauge that creeps is no news.
        s.screen.show(Some(Panel { gauges: vec![("Water", 80)], ..calm.clone() }));
        s.screen.show(Some(Panel { gauges: vec![("Water", 79)], ..calm.clone() }));
        s.rests();
        std::thread::sleep(Duration::from_millis(1100));
        let thin = strongest(&s);
        assert!((40..=52).contains(&thin), "{thin}");
        let n = s.rests();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(s.number(), n, "thin, it sleeps");
        s.screen.show(Some(Panel { down: 1, ..calm.clone() }));
        std::thread::sleep(Duration::from_millis(250));
        assert!(strongest(&s) > 200);
        // What calls for you does not fade.
        s.screen.show(Some(Panel { glow: Some((1, [255, 0, 0])), ..calm }));
        std::thread::sleep(Duration::from_millis(1700));
        assert!(strongest(&s) > 200);
    }

    #[test]
    fn a_layer_goes_over_in_steps_and_a_mark_at_once() {
        for change in [Change::Fade, Change::Glitch, Change::Spring] {
            let s = set(Design::Keys, How { change, scale: 0.5, ..How::default() });
            s.screen.show(Some(panel("ON FOOT", 0)));
            let first = s.rests();
            s.screen.show(Some(panel("ON FOOT", 0)));
            assert_eq!(s.rests(), first, "the same again is no news");
            s.screen.show(Some(panel("EXTRAS", 0)));
            let steps = s.rests() - first;
            assert!(steps >= 4, "{change:?}: only {steps} pictures on the way");
            let mut p = panel("EXTRAS", 0);
            p.sub = "SOMETHING ELSE".into();
            let before = s.number();
            s.screen.show(Some(p));
            assert_eq!(s.rests(), before + 1);
            s.screen.show(None);
            s.rests();
            assert_eq!(s.up(), [false; 4]);
        }
        let s = set(Design::Keys, How { change: Change::Still, scale: 0.5, ..How::default() });
        s.screen.show(Some(panel("ON FOOT", 0)));
        let first = s.rests();
        s.screen.show(Some(panel("EXTRAS", 0)));
        assert_eq!(s.rests(), first + 1);
    }

    #[test]
    fn a_missile_leaves_a_shadow_of_it_and_it_comes_back_from_the_middle() {
        for split in [false, true] {
            let s = set(Design::Ring, How { scale: 0.5, split, change: Change::Still, ..How::default() });
            let calm = panel("SHIP", 0);
            s.screen.show(Some(calm.clone()));
            s.rests();
            let full = strongest(&s);
            s.screen.show(Some(Panel { alarm: true, tone: Tone::Alert, ..calm.clone() }));
            std::thread::sleep(Duration::from_millis(400));
            let left = strongest(&s);
            assert!(full > 200 && (20..45).contains(&left), "{full} {left}");
            s.rests();
            s.screen.show(Some(calm));
            std::thread::sleep(Duration::from_millis(500));
            // The strongest of its middle and of its far left.
            let there = |s: &Set| {
                let of = |n: usize, from: usize, to: usize| {
                    let w = s.windows[n].lock().unwrap();
                    let p = w.1.as_ref().unwrap();
                    p.rgba.chunks_exact(4).enumerate().filter(|(n, _)| (p.w * from / 100..p.w * to / 100).contains(&(n % p.w))).map(|(_, c)| c[3]).max().unwrap()
                };
                if split { (of(0, 0, 100), of(1, 0, 100)) } else { (of(0, 48, 52), of(0, 0, 30)) }
            };
            let (middle, end) = there(&s);
            assert!(middle > 200 && end < 180, "{middle} {end}");
            s.rests();
            assert!(there(&s).1 > 200);
        }
    }

    #[test]
    fn a_seat_starts_the_hud_up_until_you_press_something() {
        let how = || How { scale: 0.5, boot: true, change: Change::Still, ..How::default() };
        let boot = |number| Some(crate::moments::Boot { number, lines: Vec::new() });
        let ship = || Panel { flying: true, boot: boot(1), ..panel("SHIP", 0) };
        for (_, design) in DESIGNS {
            for split in [false, true] {
                let s = set(design, How { split, ..how() });
                s.screen.show(Some(panel("ON FOOT", 0)));
                let first = s.rests();
                s.screen.show(Some(ship()));
                std::thread::sleep(Duration::from_millis(600));
                assert!(s.number() > first + 5, "{design:?}: it starts up");
                // The interact button was still down and is let go: that is no press.
                s.screen.show(Some(Panel { down: 0, ..ship() }));
                std::thread::sleep(Duration::from_millis(100));
                let on = s.number();
                std::thread::sleep(Duration::from_millis(100));
                assert!(s.number() > on);
                s.screen.show(Some(Panel { down: 1, ..ship() }));
                std::thread::sleep(Duration::from_millis(150));
                let on = s.number();
                std::thread::sleep(Duration::from_millis(100));
                assert_eq!(s.number(), on, "{design:?}: a press ends it");
                // Up again: it folds, though layers change at once.
                s.screen.show(Some(panel("ON FOOT", 0)));
                assert!(s.rests() > on + 4);
            }
        }
        // Switched off, nothing moves.
        let s = set(Design::Ring, How { boot: false, ..how() });
        s.screen.show(Some(panel("ON FOOT", 0)));
        let first = s.rests();
        s.screen.show(Some(ship()));
        assert_eq!(s.rests(), first + 1);
    }

    #[test]
    fn taken_apart_each_part_is_a_window_and_can_be_left_out() {
        for (name, design) in DESIGNS {
            let how = How { split: true, scale: 0.5, ..How::default() };
            let s = set(design, how.clone());
            s.screen.show(Some(panel("ON FOOT", 0)));
            s.rests();
            let up = s.up();
            assert!(up[0], "{name}");
            assert_eq!(up[1] && up[2], stand(design, true) != Stand::Whole, "{name}: {up:?}");
            s.screen.how(How { parts: [true, false, true, true], ..how.clone() });
            s.rests();
            assert!(!s.up()[1], "{name}: the left hand was left out");
            // To arrange them, all are there.
            s.screen.how(How { parts: [true, false, true, true], editing: true, ..how });
            s.rests();
            assert_eq!(s.up(), if stand(design, true) == Stand::Whole { [true, false, false, false] } else { [true; 4] }, "{name}");
        }
    }

    #[test]
    fn a_box_being_moved_has_no_holes() {
        let s = set(Design::Orbit, How { split: true, editing: true, scale: 0.5, ..How::default() });
        s.screen.show(Some(panel("ON FOOT", 0)));
        s.rests();
        for w in &s.windows {
            let w = w.lock().unwrap();
            let p = w.1.as_ref().unwrap();
            // Rounded corners of a small box may be empty; not more than that.
            let holes = p.rgba.chunks_exact(4).filter(|c| c[3] == 0).count();
            assert!(holes * 50 < p.w * p.h, "{holes} of {}", p.w * p.h);
        }
    }

    #[test]
    fn the_curve_is_for_one_piece() {
        let tall = |how: How| {
            let s = set(Design::Keys, How { scale: 0.5, ..how });
            s.screen.show(Some(panel("ON FOOT", 0)));
            s.rests();
            let w = s.windows[0].lock().unwrap();
            w.1.as_ref().unwrap().h
        };
        let flat = tall(How::default());
        assert_eq!(tall(How { curve: 1.0, ..How::default() }), flat + 30);
        assert_eq!(tall(How { curve: 1.0, split: true, ..How::default() }), tall(How { split: true, ..How::default() }));
    }
}
