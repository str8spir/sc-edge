//! What the HUD strip says, made from the same table the buttons work by.

use crate::buttons::{self, Buttons};
use crate::map::{Bind, Context, How, Mapper, Sheet};

/// How the strip is coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Normal,
    Car,
    Alert,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub buttons: Buttons,
    /// One or the other, not both together.
    pub either: bool,
    pub how: String,
    /// What it is: the label in the app's own table, which stays when you call it something else.
    pub id: String,
    pub label: String,
    /// Whether the thing it switches is on, where that is known or guessed.
    pub mark: Option<Mark>,
    /// You know it by now: its sign is enough.
    pub known: bool,
}

impl Chip {
    pub fn new(buttons: Buttons, how: &str, label: &str) -> Chip {
        Chip { buttons, either: false, how: how.to_owned(), id: label.to_owned(), label: label.to_owned(), mark: None, known: false }
    }

    /// Says something else from now on, and is something else.
    fn becomes(&mut self, word: &str, how: &str) {
        // Your own word for it stays.
        if self.label == self.id {
            self.label = word.to_owned();
        }
        (self.id, self.how) = (word.to_owned(), how.to_owned());
    }

    /// The name with how it stands: "decoy: 24".
    fn tell(&mut self, state: Option<impl std::fmt::Display>) {
        if let Some(state) = state {
            self.label = format!("{}: {state}", self.label);
        }
    }
}

/// On or off. `assumed`: the game does not say, so it follows your presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub on: bool,
    pub assumed: bool,
}

/// What is known about the things the buttons switch.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub torch: bool,
    pub laser: bool,
    /// VR on the game's flat screen.
    pub theater: bool,
    pub helmet: Option<bool>,
    pub lights: Option<bool>,
    pub engines: Option<bool>,
    pub guns: Option<bool>,
    pub shields: Option<bool>,
    pub power: Option<bool>,
    pub decoys: Option<u32>,
    pub noise: Option<u32>,
    pub gear: Option<bool>,
    pub vtol: Option<bool>,
    pub decoupled: Option<bool>,
    /// In a ship: whether it is in NAV; `None` when the game has not said.
    pub nav: Option<bool>,
    /// The quantum drive waits for your press.
    pub ready: bool,
    pub missile: bool,
    /// The bright half of the pulse.
    pub lit: bool,
    /// On foot with health under half.
    pub low: bool,
    pub medgun: bool,
    /// The jump under way: time and distance left, and where to.
    pub travel: Option<String>,
    /// A craft with no shields.
    pub unshielded: bool,
    /// Stealth, the third of the ship's master modes.
    pub stealth: bool,
    pub wings: Option<bool>,
    /// Any door open.
    pub doors: Option<bool>,
    /// No gun fires here.
    pub armistice: bool,
    /// The gun group that fires, where the design has room for its name.
    pub group: Option<String>,
    /// "Spooling 40%", on the way to a jump.
    pub spool: Option<String>,
    /// The body's needs, and the button for the helmet when that is what is missing.
    pub notice: Option<(Buttons, String)>,
    /// Another med pen would do harm.
    pub drugged: bool,
    /// Light amplification.
    pub lamp: Option<bool>,
    /// The wall at the end of R2 stands before the jump.
    pub wall: bool,
    /// How you or your ship are, in percent.
    pub gauges: Vec<(&'static str, u8)>,
    /// What the dials hold as something liquid, in percent.
    pub tanks: [Option<(&'static str, u8)>; 2],
    /// The ship's shield faces in percent, while its shields are on.
    pub faces: Vec<u8>,
    /// What the options menu's rows stand at.
    pub options: Vec<(&'static str, String)>,
    /// The height and the sinking on the way down.
    pub ground: Option<String>,
    /// The gear's button, while you come down with the gear still in.
    pub gear_up: Buttons,
    /// The contract you track, in a line.
    pub contract: Option<String>,
    /// What to do next with the ship.
    pub steps: Option<Steps>,
    /// The seat you just took.
    pub boot: Option<crate::moments::Boot>,
    /// What a hit left you and what you had, in percent, for a moment.
    pub hurt: Vec<(&'static str, u8, u8)>,
    /// A missile clears the HUD of all but what helps.
    pub clears: bool,
}

/// A check list as the HUD shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Steps {
    pub title: &'static str,
    pub items: Vec<(&'static str, bool)>,
    /// How the next one is done: the buttons and how to press them.
    pub by: Option<(Buttons, String)>,
}

impl Steps {
    /// The button for each line is the one in your own table.
    pub fn of(list: &crate::routine::List, m: &Mapper) -> Steps {
        let by = list.next().filter(|i| !i.by.is_empty()).and_then(|i| m.binds.iter().find(|b| b.id == i.by && m.applies(b)));
        Steps { title: list.title, items: list.items.iter().map(|i| (i.word, i.done)).collect(), by: by.map(|b| (b.buttons, how(b.how).to_owned())) }
    }
}

/// The shield's faces in fives, for the same reason: front, back, left, right; or front, back; or one.
pub fn faces(ship: &crate::snapshot::Ship) -> Vec<u8> {
    if ship.shields_off || crate::ship::unshielded(&ship.class) {
        return Vec::new();
    }
    ship.faces.iter().map(|f| ((f * 20.0).round() * 5.0) as u8).collect()
}

/// What fills the two dials: both tanks of a ship, fuel and hull of a car, health and water or air of your own.
pub fn tanks(s: &crate::snapshot::Snapshot, on_foot: bool) -> [Option<(&'static str, u8)>; 2] {
    let of = |name, v: Option<f32>| v.map(|v| (name, (v * 100.0).round() as u8));
    match s.ship.as_ref().filter(|_| !on_foot) {
        Some(ship) if ship.ground && ship.quantum_fuel.is_none() => [of("Hydrogen", ship.hydrogen), of("Hull", ship.health)],
        Some(ship) => [of("Hydrogen", ship.hydrogen), of("Quantum", ship.quantum_fuel)],
        None if s.breathable == Some(false) && s.oxygen.is_some() => [of("Health", s.health), of("Oxygen", s.oxygen)],
        None => [of("Health", s.health), of("Water", s.thirst.filter(|v| *v > 0.0))],
    }
}

/// How you are on foot, or your craft in a seat, as far as the game says; the three that matter most. In fives
/// while all is well, so that the HUD is not drawn anew for every scratch.
pub fn gauges(s: &crate::snapshot::Snapshot, on_foot: bool) -> Vec<(&'static str, u8)> {
    let ship = s.ship.as_ref().filter(|_| !on_foot);
    let all = match ship {
        Some(ship) => {
            let shields = ship.shields.filter(|_| !ship.shields_off && !crate::ship::unshielded(&ship.class));
            // Two tanks: what the engines burn, and what the quantum drive does.
            vec![("Shields", shields), ("Hull", ship.health), ("Hydrogen", ship.hydrogen), ("Quantum", ship.quantum_fuel)]
        }
        // Oxygen is news only where the air is not. Nothing at all in a gauge means there is no such gauge.
        None => vec![("Health", s.health), ("Oxygen", s.oxygen.filter(|_| s.breathable == Some(false))), ("Water", s.thirst.filter(|v| *v > 0.0)), ("Food", s.hunger.filter(|v| *v > 0.0))],
    };
    let mut all: Vec<_> = all.into_iter().filter_map(|(n, v)| v.map(|v| (n, (v * 100.0).round() as u8))).map(|(n, v)| (n, if v > 30 { (v + 2) / 5 * 5 } else { v })).collect();
    if ship.is_none() && all.len() > 3 {
        // Four on foot: the needs share a place, the one you are shorter of.
        let more = if all[2].1 <= all[3].1 { 3 } else { 2 };
        all.remove(more);
    }
    all
}

/// Whether the thing a voice command switches is on, where the game tells. By the command's id.
pub fn switched(id: &str, f: &Facts) -> Option<bool> {
    match id {
        "gear" => f.gear,
        "lights" => f.lights,
        "engines" => f.engines,
        "guns" => f.guns,
        "shields" => f.shields,
        "power" => f.power,
        "doors" => f.doors,
        "wings" => f.wings,
        "vtol" => f.vtol,
        "helmet" => f.helmet,
        "torch" => Some(f.torch),
        "theater" => Some(f.theater),
        // On is NAV, off is SCM.
        "master" => f.nav,
        _ => None,
    }
}

/// "Arriving in 1:05  4.2 Gm  Hurston"
pub fn travel_line(eta: Option<f32>, metres: Option<f64>, to: &str) -> String {
    let mut line = match eta {
        Some(s) => format!("Arriving in {}:{:02}", s.ceil() as u32 / 60, s.ceil() as u32 % 60),
        None => "Travelling".to_owned(),
    };
    if let Some(m) = metres {
        line += &match m {
            m if m >= 1e9 => format!("  {:.1} Gm", m / 1e9),
            m if m >= 1e6 => format!("  {:.0} Mm", m / 1e6),
            m => format!("  {:.0} km", m / 1e3),
        };
    }
    if !to.is_empty() {
        line += &format!("  {to}");
    }
    line
}

/// The colour of what to press next.
pub const NEXT: [u8; 3] = [120, 225, 255];

/// Health under half, a drive ready, a jump under way: tiles that come up above the strip.
fn alerts(panel: &mut Panel, f: &Facts) {
    if f.unshielded {
        panel.chips.retain(|c| !c.id.starts_with("shields"));
    }
    let tile = Chip::new;
    if f.low {
        let (down, right) = (buttons::bit("down"), buttons::bit("right"));
        panel.pops.push(tile(down, "x2", if f.drugged { "Med pen: drug level high" } else { "Med pen" }));
        if f.medgun {
            panel.pops.push(tile(right, "", "Medgun"));
        }
        panel.glow = Some((down | right, [255, 70, 70]));
        panel.beat = f.lit;
    }
    let r2 = buttons::bit("r2");
    if f.ready && f.nav == Some(true) && panel.chips.iter().any(|c| c.buttons == r2) {
        panel.pops.push(tile(r2, "hold", if f.wall { "Quantum travel: full pull" } else { "Quantum travel" }));
    }
    if let Some(line) = f.travel.as_ref().or(f.spool.as_ref().filter(|_| panel.badge == "SHIP")) {
        panel.pops.push(tile(0, "", line));
    }
    if let Some(line) = &f.ground {
        panel.pops.push(tile(0, "", line));
    }
    if f.gear_up != 0 {
        panel.pops.push(tile(f.gear_up, "", "Gear still up"));
        panel.glow = Some((panel.glow.map_or(0, |g| g.0) | f.gear_up, [255, 178, 56]));
        panel.beat = f.lit;
    }
    if let Some(line) = &f.contract {
        panel.pops.push(tile(0, "", line));
    }
    // The next step's button is lit where it stands, or first the layer it is in.
    if let Some((buttons, _)) = f.steps.as_ref().and_then(|s| s.by.as_ref()).filter(|_| panel.glow.is_none()) {
        let layer = buttons & (buttons::bit("l1") | buttons::bit("r1")) & !panel.held;
        panel.glow = Some((if layer != 0 { layer } else { *buttons }, NEXT));
        panel.beat = true;
    }
    panel.steps = f.steps.clone();
    // The needs of the body wait until nothing else is up there; no air does not.
    if let Some((buttons, text)) = f.notice.as_ref().filter(|n| n.0 != 0 || panel.pops.is_empty()) {
        panel.pops.push(tile(*buttons, "", text));
        if *buttons != 0 {
            panel.glow = Some((panel.glow.map_or(0, |g| g.0) | buttons, [255, 70, 70]));
            panel.beat = f.lit;
        }
    }
}

/// Puts the marks and counts on the tiles they belong to.
pub fn mark(panel: &mut Panel, f: &Facts) {
    ship_state(panel, f);
    alerts(panel, f);
    panel.gauges = f.gauges.clone();
    panel.tanks = f.tanks;
    panel.faces = f.faces.clone();
    panel.bars = f.hurt.clone();
    panel.boot = f.boot.clone();
    // Under a missile nothing else may come up, once there is something to press against it.
    panel.alarm = f.clears && f.missile && panel.pops.iter().any(counters);
    if panel.alarm {
        panel.pops.retain(counters);
        panel.steps = None;
    }
    for c in &mut panel.pops {
        match c.id.as_str() {
            "decoy" => c.tell(f.decoys),
            "noise" => c.tell(f.noise),
            _ => {}
        }
    }
    let foot = |on: bool| Some(Mark { on, assumed: true });
    let told = |on: Option<bool>| on.map(|on| Mark { on, assumed: false });
    for c in &mut panel.chips {
        match c.id.as_str() {
            "flashlight" => c.mark = foot(f.torch),
            "laser / light" => c.mark = foot(f.laser),
            "helmet" => c.mark = told(f.helmet),
            // The second thing on its button, where a lamp would stand for the first.
            "theater mode" if f.theater => c.label = "leave theater".into(),
            "lights" => c.mark = told(f.lights),
            "engines" | "engines power" | "engines on / off" => c.mark = told(f.engines),
            "weapons" | "guns power" | "guns on / off" => c.mark = told(f.guns),
            "shields" | "shields power" | "shields on / off" => c.mark = told(f.shields),
            "power all" | "power off / on" => {
                let any = [f.engines, f.guns, f.shields].iter().any(|v| *v == Some(true));
                c.mark = told(f.engines.map(|_| any));
            }
            "gear" => c.mark = told(f.gear),
            "VTOL" => c.mark = told(f.vtol),
            "decouple" => c.mark = told(f.decoupled),
            "wing config" => c.mark = told(f.wings),
            "lamp" => c.mark = told(f.lamp),
            "next gun group" => {
                if f.group.is_some() && c.label == c.id {
                    c.label = "gun group".to_owned();
                }
                // "All Weapons" is the game's name for one: the first word says it.
                c.tell(f.group.as_deref().map(|g| g.strip_suffix(" weapons").unwrap_or(g)));
            }
            "doors" => c.mark = told(f.doors),
            "fire" if f.armistice && c.buttons == buttons::bit("r2") => c.tell(Some("armistice")),
            "fire" if c.buttons == buttons::bit("r2") => c.tell(f.group.as_ref()),
            "decoy" => c.tell(f.decoys),
            "noise" => c.tell(f.noise),
            // The setup menu's rows say how things stand.
            "wing shape" => c.tell(f.wings.map(|w| if w { "out" } else { "in" })),
            id => {
                let value = f.options.iter().find(|o| o.0 == id).map(|o| &o.1);
                c.tell(value);
            }
        }
        // Doors come as a second way on another button's tile, so they say what a press would do.
        if let Some(open) = f.doors {
            c.label = c.label.replace("all doors", if open { "close doors" } else { "open doors" });
        }
    }
}

fn counters(c: &Chip) -> bool {
    ["decoy", "noise"].contains(&c.id.as_str())
}

/// What the ship is doing changes what some tiles say.
fn ship_state(panel: &mut Panel, f: &Facts) {
    let r2 = buttons::bit("r2");
    if f.nav == Some(true) {
        // Countermeasures do nothing in NAV.
        panel.chips.retain(|c| !counters(c));
        panel.pops.retain(|c| !counters(c));
    } else if f.missile {
        if !panel.pops.iter().any(counters) {
            let found: Vec<Chip> = panel.chips.iter().filter(|c| counters(c)).cloned().collect();
            panel.pops.extend(found);
        }
        match panel.pops.iter().find(|c| counters(c)) {
            Some(c) => (panel.glow, panel.beat) = (Some((c.buttons, [255, 70, 70])), f.lit),
            // In a held layer or a menu that button does something else: guns off, for one.
            None => {
                let layer = panel.held & (buttons::bit("l1") | buttons::bit("r1")) != 0;
                panel.pops.push(Chip::new(0, "", if layer { "Missile! Let go for decoys" } else { "Missile!" }));
            }
        }
    }
    let Some(nav) = f.nav else { return };
    // In NAV the trigger has no job until the drive would take it.
    if nav && !f.ready {
        panel.chips.retain(|c| !(c.buttons == r2 && c.id.starts_with("fire / hold: quantum")));
    }
    for c in &mut panel.chips {
        if c.buttons == r2 && c.id.starts_with("fire / hold: quantum") {
            if nav { c.becomes("quantum travel", "hold") } else { c.becomes("fire", "") }
        }
    }
    if panel.badge == "SHIP" {
        let mode = if nav { "NAV" } else if f.stealth { "STEALTH" } else { "SCM" };
        panel.sub = if panel.sub.is_empty() || panel.sub == "FLYING" { mode.to_owned() } else { format!("{mode}, {}", panel.sub) };
    }
    if nav && f.ready && panel.chips.iter().any(|c| c.buttons == r2) {
        panel.glow = Some((r2, [80, 240, 140]));
        panel.beat = f.lit;
    }
}

/// One layer in the legend.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub buttons: Buttons,
    pub how: &'static str,
    pub name: &'static str,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Panel {
    pub badge: String,
    pub sub: String,
    pub tone: Tone,
    pub chips: Vec<Chip>,
    pub legend: Vec<Tab>,
    pub hint: Option<&'static str>,
    /// The app's own word on pad and game, at the right end.
    pub status: String,
    /// The colour of this mode, and the picture beside its name.
    pub accent: [u8; 3],
    pub icon: &'static str,
    /// The layer button being held: tiles leave it out and start with "+".
    pub held: Buttons,
    /// With two set rows: how many tiles the first one has; 0 wraps as it comes.
    pub split: usize,
    /// Tiles that come up above the strip only while they matter.
    pub pops: Vec<Chip>,
    /// The check list above those.
    pub steps: Option<Steps>,
    /// The bars above those, while a hit is fresh.
    pub bars: Vec<(&'static str, u8, u8)>,
    /// A missile is on its way: only the countermeasures stay, large.
    pub alarm: bool,
    /// Turned over for a fight.
    pub fight: bool,
    /// The ship whose seat you took just now, and whether you sit in one.
    pub boot: Option<crate::moments::Boot>,
    pub flying: bool,
    /// How you or your ship are, in percent, for a design with room for it.
    pub gauges: Vec<(&'static str, u8)>,
    /// What the dials hold, left and right, in percent.
    pub tanks: [Option<(&'static str, u8)>; 2],
    /// Where each will stand in a minute, at the rate of late.
    pub soon: [Option<u8>; 2],
    /// The ship's shield faces in percent: front, back, left, right; or front, back; or one.
    pub faces: Vec<u8>,
    /// How far the hold of the button now down is, in eighths.
    pub wait: u8,
    /// The tile that wants attention, and its colour.
    pub glow: Option<(Buttons, [u8; 3])>,
    /// The bright half of the pulse.
    pub beat: bool,
    /// Buttons down now, and those down long enough for their hold.
    pub down: Buttons,
    pub long: Buttons,
}

/// The "Held item" pill. The game's log says nothing when you throw, drop or eat what you hold, so the
/// pill goes after a while without use; a trigger brings it back, and putting away takes it at once.
#[derive(Default)]
pub struct ItemPill {
    item: u64,
    until: f64,
}

pub const ITEM_SHOWN: f64 = 20.0;

impl ItemPill {
    /// Whether to show it: `item` is what the log has in your hand, `used` a trigger down, `away` put away.
    pub fn step(&mut self, t: f64, item: u64, used: bool, away: bool) -> bool {
        if item != self.item || used {
            (self.item, self.until) = (item, t + ITEM_SHOWN);
        }
        if away {
            self.until = t;
        }
        t < self.until
    }
}

fn how(h: How) -> &'static str {
    match h {
        How::Press | How::Tap => "",
        How::Hold => "hold",
        How::Double | How::DoubleAlso => "x2",
    }
}

/// Tiles left off the strip while their buttons still work: what needs no reminding.
pub const HIDDEN: [&str; 4] = ["lean", "crouch", "jump", "prone"];

pub struct Hud {
    since: [f64; 31],
    was: Buttons,
    pub hide: Vec<String>,
}

impl Default for Hud {
    fn default() -> Self {
        Hud { since: [0.0; 31], was: 0, hide: HIDDEN.map(str::to_owned).to_vec() }
    }
}

/// The rows that work here and now, each button and way only once.
fn live<'a>(m: &'a Mapper, hide: &[String]) -> Vec<&'a Bind> {
    let mut seen: Vec<(Buttons, How)> = Vec::new();
    m.binds
        .iter()
        .filter(|b| b.sheet == m.sheet && m.applies(b))
        .filter(|b| !b.aim || m.aiming())
        .filter(|b| b.label != "swipe: speed limit" || m.play.limiter > 0.0)
        // The beam and the sights show their own few; the rest still works.
        .filter(|b| {
            let tags = &m.place().tags;
            let one_of = |names: &[&str]| names.iter().any(|n| b.buttons == buttons::bit(n));
            if m.sheet != Sheet::Main {
                true
            } else if tags.contains(&"tractor") {
                b.places.iter().any(|p| p == "tractor") || one_of(&["back-left", "back-right", "triangle"]) || (m.place().context == Context::Eva && (one_of(&["fn-left", "fn-right"]) || b.id == "brake"))
            } else {
                !(tags.contains(&"aiming") && one_of(&["back-left", "back-right", "circle"]))
            }
        })
        .filter(|b| !hide.iter().any(|h| b.label == *h || b.id == *h || b.label.starts_with(&format!("{h} "))))
        // Already down the sights: no need to say L2 aims.
        .filter(|b| !(m.place().tags.contains(&"aiming") && b.id == "aim"))
        .filter(|b| {
            let way = (b.buttons, match b.how { How::Tap => How::Press, How::DoubleAlso => How::Double, h => h });
            let new = !seen.contains(&way);
            seen.push(way);
            new && !b.label.is_empty()
        })
        .collect()
}

impl Hud {
    pub fn step(&mut self, t: f64, held: Buttons, m: &Mapper, has_data: bool, warning: bool) -> Panel {
        for i in buttons::each(held & !self.was) {
            self.since[i] = t;
        }
        self.was = held;
        // Held all the time in play: these do not narrow the strip until held on purpose.
        let slow = ["fn-left", "fn-right", "back-left", "back-right", "l3", "r3", "r1"].iter().fold(0, |a, n| a | buttons::bit(n));
        // In a ship or vehicle R1 is a layer and opens at once; the strafe buttons never narrow the strip.
        let flying = m.place().context == Context::Ship;
        let slow = if flying || m.place().context == Context::Car { slow & !buttons::bit("r1") } else { slow };
        let strafers = if flying { ["fn-left", "fn-right", "back-left", "back-right"].iter().fold(0, |a, n| a | buttons::bit(n)) } else { 0 };
        let never = ["l2", "r2", "ls-up", "ls-down", "ls-left", "ls-right", "rs-up", "rs-down", "rs-left", "rs-right"].iter().fold(0, |a, n| a | buttons::bit(n));
        let focus = buttons::each(held & !never & !strafers)
            .filter(|&i| t - self.since[i] >= if slow & (1 << i) != 0 { m.long } else { 0.1 })
            .fold(0, |a, i| a | 1 << i);

        let aiming = m.place().tags.contains(&"aiming");
        let chip = |b: &&Bind| {
            let label = if aiming && b.id.starts_with("reload / ") && b.label == b.id { "reload".to_owned() } else { b.label.clone() };
            let label = label.replace("3 s locks", &format!("{} s locks", m.latch));
            Chip { id: b.id.clone(), ..Chip::new(b.buttons, how(b.how), &label) }
        };
        let rows = live(m, &self.hide);
        let place = m.place();
        let situation = match place.context {
            Context::Safe if has_data => "STANDBY",
            Context::Safe => "NO GAME DATA",
            Context::Foot => "ON FOOT",
            Context::Eva => "ZERO-G",
            Context::Menu => "MENU",
            Context::Bag => "INVENTORY",
            Context::Mobi if place.tags.contains(&"starmap") => "STAR MAP",
            Context::Mobi => "MOBIGLAS",
            Context::Seated => "SEATED",
            Context::Ship => "SHIP",
            Context::Turret => "TURRET",
            Context::Car => "DRIVING",
        };
        let finer = place.tags.iter().find(|t| !["hands", "starmap"].contains(t)).map_or(String::new(), |t| t.to_uppercase());
        let sheet = match m.sheet {
            Sheet::Main => None,
            Sheet::Comms => Some("COMMS"),
            Sheet::Ps => Some("MOBIGLAS"),
            Sheet::Camera => Some("CAMERA"),
            Sheet::AdvCam => Some("ADVANCED CAMERA"),
            Sheet::Rotate => Some("ROTATE OBJ"),
        };
        let mut tone = if place.context == Context::Car { Tone::Car } else { Tone::Normal };
        // A held layer shows all of itself; only in the main one does a held button narrow the strip.
        // Only a layer button, held first, opens a view of its own. Any other held button is lit where it is.
        let layers = buttons::bit("l1") | buttons::bit("r1");
        let layer = focus & layers != 0 && rows.iter().any(|b| b.buttons & focus == focus && b.buttons.count_ones() > 1);
        let narrowed: Vec<Chip> = rows.iter().filter(|b| m.sheet == Sheet::Main && layer && b.buttons & focus == focus)
            // A third button is offered only once the other two are held.
            .filter(|b| b.buttons.count_ones() < 3 || focus.count_ones() >= 2)
            .filter(|b| !(focus.count_ones() >= 2 && b.buttons == focus))
            .filter(|b| !(focus == buttons::bit("l1") && b.id == "power off / on")).map(chip).collect();
        let narrowed_on = if narrowed.is_empty() { 0 } else { focus };
        let (badge, sub, chips) = if m.off {
            tone = Tone::Alert;
            let back = Chip::new(buttons::bit("create") | buttons::bit("options"), "hold", "buttons back on");
            ("OFF".to_owned(), "PLAIN PAD".to_owned(), vec![back])
        } else if !narrowed.is_empty() {
            let of = |n: &str| matches!(place.context, Context::Ship | Context::Car) && focus == buttons::bit("r1") | buttons::bit(n);
            let name = if of("cross") { "ENGINES POWER".to_owned() } else if of("circle") { "SHIELDS POWER".to_owned() } else if of("square") { "GUNS POWER".to_owned() } else { format!("HOLD {}", buttons::label(focus).to_uppercase()) };
            (name, sheet.unwrap_or(situation).to_owned(), narrowed)
        } else {
            let mut idle: Vec<&Bind> = rows.clone();
            // On foot, driving and in a ship the L1 combinations show only while L1 is held.
            if matches!(place.context, Context::Foot | Context::Eva | Context::Car | Context::Ship | Context::Turret | Context::Menu) {
                idle.retain(|b| b.buttons & (buttons::bit("l1") | buttons::bit("r1")) == 0 || b.buttons.count_ones() == 1);
            }
            // What belongs to this place goes before what is everywhere.
            // Rows of this place alone first, then those of several, then what is everywhere.
            idle.sort_by_key(|b| (!b.idle, match b.places.len() { 1 => 0, 0 => 2, _ => 1 }));
            let chips = idle.iter().map(chip).collect();
            if warning {
                tone = Tone::Alert;
                ("MISSILE".to_owned(), "INCOMING".to_owned(), chips)
            } else {
                (sheet.unwrap_or(situation).to_owned(), if sheet.is_some() { situation.to_owned() } else { finer }, chips)
            }
        };
        let (badge, sub, mut chips) = if m.using() && !m.off {
            let c = |b: &str, label: &str| Chip::new(buttons::bit(b), "", label);
            let click = vec![c("cross", "click / hold: radial"), c("square", "right click"), c("r3", "middle click"), c("r2", "zoom in / scroll up"), c("l2", "zoom out / scroll down"), c("circle", "back")];
            let scroll = if m.place().tags.contains(&"medical") { "up / down: medications" } else { "up / down: scroll" };
            let mut list = vec![c("touchpad", "finger: cursor"), c("rs-up", scroll)];
            list.extend(click);
            if m.place().context == Context::Car {
                list = vec![c("touchpad", "finger: cursor"), c("cross", "left click"), c("square", "right click"), c("circle", "back"), c("up", "scroll up"), c("down", "scroll down"), c("r2", "drive"), c("l2", "brake / reverse")];
            }
            if m.latched {
                list.push(c("triangle", "leave"));
                ("INTERACT".to_owned(), "LOCKED".to_owned(), list)
            } else {
                ("INTERACT".to_owned(), "LET GO TO CLOSE".to_owned(), list)
            }
        } else {
            (badge, sub, chips)
        };
        let bit = buttons::bit;
        // mobiGlas and the map: where to go on the first row, what to do on the second, the keyboard in its middle.
        let mut split = 0;
        if place.tags.contains(&"contacts") && m.sheet == Sheet::Main && narrowed_on == 0 && !m.off {
            chips = ["cross", "square", "r2", "l2", "l1", "circle"].iter().filter_map(|n| chips.iter().find(|c| c.buttons == bit(n)).cloned()).collect();
        }
        if place.context == Context::Mobi && !place.tags.contains(&"contacts") && m.sheet == Sheet::Main && narrowed_on == 0 && !m.off {
            let pick = |names: &[&str]| -> Vec<Chip> { names.iter().filter_map(|n| chips.iter().find(|c| c.buttons == bit(n)).cloned()).collect() };
            let mut first = pick(&["triangle", "right", "left"]);
            split = first.len();
            first.extend(pick(&["cross", "square", "r2", "l1", "l2", "circle"]));
            chips = first;
        }
        // In a seat at the controls: what needs no tile comes up only while it is used.
        let mut pops = Vec::new();
        if matches!(place.context, Context::Ship | Context::Turret) && !m.off {
            for c in &mut chips {
                if c.id.starts_with("interaction / hold: menu") {
                    let how = c.how.clone();
                    c.becomes("interaction", &how);
                }
            }
            chips.retain(|c| c.id != "change view");
        }
        if flying && m.sheet == Sheet::Main && !m.off {
            let down = |c: &Chip| held & c.buttons == c.buttons;
            pops.extend(chips.iter().filter(|c| c.id.starts_with("strafe") && down(c)).cloned());
            chips.retain(|c| !c.id.starts_with("strafe"));
            if focus & (bit("l1") | bit("r1")) == 0 {
                pops.extend(chips.iter().filter(|c| c.buttons == bit("square") && held & c.buttons != 0).cloned());
            }
        }
        if let Some((steps, _)) = m.limited.filter(|l| flying && !m.off && t - l.1 < 1.2) {
            pops.push(Chip::new(bit("touchpad"), "", &format!("speed limit {steps:+}")));
        }
        let l1 = m.sheet == Sheet::Main && focus & bit("l1") != 0;
        let tab = |buttons, how, name, active| Tab { buttons, how, name, active };
        let mut legend = vec![
            tab(0, "", "MAIN", !m.off && m.sheet == Sheet::Main && !l1 && focus & bit("r1") == 0),
            tab(bit("l1"), "hold", "EXTRAS", l1),
            tab(bit("r1"), "hold", "POWER", m.sheet == Sheet::Main && focus & bit("r1") != 0 && !l1),
            tab(bit("mute"), "hold", "COMMS", m.sheet == Sheet::Comms),
            tab(bit("create"), "hold", "CAMERA", matches!(m.sheet, Sheet::Camera | Sheet::AdvCam)),
        ];
        if m.off {
            legend.push(tab(bit("create") | bit("options"), "hold", "OFF / ON", true));
        }
        if !matches!(place.context, Context::Ship | Context::Car) {
            legend.retain(|t| t.name != "POWER");
        }
        if place.tags.contains(&"tractor") {
            legend.retain(|t| t.name != "EXTRAS");
        }
        // The inventory has no layers: nothing to list but its own buttons.
        if matches!(place.context, Context::Bag | Context::Mobi) && !m.off {
            legend.clear();
        }
        // The way back stands at the end of the legend, and only while there is something to leave.
        let layered = flying && narrowed_on & (bit("l1") | bit("r1")) != 0;
        if !m.off && (layered || (m.panel_open() && split == 0 && !place.tags.contains(&"contacts"))) {
            legend.push(tab(bit("back-left") | bit("back-right"), "", "BACK", false));
        }
        let has = |t: &str| place.tags.contains(&t);
        let (accent, icon) = if tone == Tone::Alert {
            ([255, 82, 70], "close")
        } else if m.sheet == Sheet::Rotate {
            ([183, 156, 255], "rotate")
        } else if m.sheet == Sheet::Comms {
            ([111, 227, 154], "chat")
        } else if m.sheet != Sheet::Main {
            ([86, 214, 255], if m.sheet == Sheet::Ps { "menu" } else { "view" })
        } else if has("aiming") {
            ([255, 107, 107], "fire")
        } else if has("weapon") {
            ([255, 181, 71], "rifle")
        } else if has("tractor") {
            ([183, 156, 255], "beam")
        } else if place.context == Context::Car {
            ([255, 178, 56], "")
        } else {
            ([86, 214, 255], "")
        };
        let badge = if has("aiming") && m.sheet == Sheet::Main && badge == situation { "AIMING".to_owned() } else { badge };
        let sub = if badge == "AIMING" { String::new() } else { sub };
        let held = match m.sheet {
            _ if m.off => 0,
            Sheet::Comms => bit("mute"),
            Sheet::Camera => bit("create"),
            Sheet::Ps => bit("ps"),
            Sheet::AdvCam => 0,
            Sheet::Rotate => bit("up"),
            Sheet::Main if narrowed_on != 0 => narrowed_on,
            Sheet::Main => 0,
        };
        // An open menu takes the strip: its rows, the chosen one filled.
        let (mut badge, mut sub, mut held, mut split) = (badge, sub, held, split);
        if let Some(menu) = m.menu {
            let one = |b: Buttons, either: bool, label: &str, on: bool| Chip { either, mark: on.then_some(Mark { on: true, assumed: false }), ..Chip::new(b, "", label) };
            let mut list: Vec<Chip> = menu.rows(&m.direct).iter().enumerate().map(|(n, r)| one(0, true, r.label, n == menu.at)).collect();
            list.push(one(bit("left") | bit("right"), true, "choose", false));
            list.push(one(bit("cross"), false, "use", false));
            list.push(one(bit("circle"), false, "close", false));
            (badge, sub, chips, held, split) = (menu.title().to_owned(), String::new(), list, 0, 0);
            legend.clear();
            pops.clear();
        }
        let down = if m.menu.is_some() { 0 } else { self.was };
        let long = buttons::each(down).filter(|&i| t - self.since[i] >= m.long).fold(0, |a, i| a | 1 << i);
        // Only a button with a hold to reach has a way to go.
        let holds = |i: &usize| chips.iter().any(|c| c.buttons & (1 << i) != 0 && (c.how == "hold" || c.id.contains("hold: ")));
        let wait = buttons::each(down & !long & !held).filter(holds).map(|i| ((t - self.since[i]) / m.long * 8.0).clamp(0.0, 8.0) as u8).max().unwrap_or(0);
        Panel { badge, sub, tone, chips, legend, hint: None, status: String::new(), accent, icon, held, split, pops, wait, down, long, flying, ..Panel::default() }
    }
}

#[cfg(test)]
mod gauge_tests {
    use super::gauges;
    use crate::snapshot::{Ship, Snapshot};

    #[test]
    fn the_three_that_matter_most() {
        let me = Snapshot { health: Some(0.98), oxygen: Some(0.9), hunger: Some(0.28), thirst: Some(0.61), breathable: Some(true), ..Snapshot::default() };
        assert_eq!(gauges(&me, true), [("Health", 100), ("Water", 60), ("Food", 28)]);
        // Without air the oxygen counts, and of the needs the one you are shorter of.
        assert_eq!(gauges(&Snapshot { breathable: Some(false), ..me.clone() }, true), [("Health", 100), ("Oxygen", 90), ("Food", 28)]);
        let ship = Ship { class: "AEGS_Gladius".into(), shields: Some(0.52), health: Some(1.0), hydrogen: Some(0.2), ..Ship::default() };
        let seat = Snapshot { ship: Some(ship.clone()), ..me.clone() };
        assert_eq!(gauges(&seat, false), [("Shields", 50), ("Hull", 100), ("Hydrogen", 20)]);
        let far = Snapshot { ship: Some(Ship { quantum_fuel: Some(0.442), ..ship.clone() }), ..me.clone() };
        assert_eq!(gauges(&far, false)[3], ("Quantum", 45));
        assert_eq!(super::tanks(&far, false), [Some(("Hydrogen", 20)), Some(("Quantum", 44))]);
        assert_eq!(super::tanks(&seat, false)[1], None, "no quantum drive, no tank for it");
        assert_eq!(super::tanks(&far, true).map(|t| t.map(|t| t.0)), [Some("Health"), Some("Water")]);
        assert_eq!(gauges(&Snapshot { ship: Some(Ship { shields_off: true, ..ship }), ..me }, false)[0].0, "Hull");
        assert_eq!(gauges(&Snapshot::default(), true), [], "nothing told, nothing shown");
    }
}

#[cfg(test)]
mod item_tests {
    use super::*;

    fn panel(badge: &str, chips: &[(&str, &str)]) -> Panel {
        let chips = chips.iter().map(|(b, l)| Chip::new(buttons::bit(b), "", l)).collect();
        Panel { badge: badge.into(), chips, ..Panel::default() }
    }

    fn labels(p: &Panel) -> Vec<&str> {
        p.chips.iter().map(|c| c.label.as_str()).collect()
    }

    #[test]
    fn tiles_say_how_things_stand() {
        let ship = panel("SHIP", &[("r2", "fire / hold: quantum jump"), ("down", "gear / 2x: all doors"), ("right", "wing config")]);
        let scm = Facts { nav: Some(false), stealth: true, doors: Some(true), wings: Some(true), group: Some("all weapons".into()), ..Facts::default() };
        let mut p = ship.clone();
        mark(&mut p, &scm);
        assert_eq!(labels(&p), ["fire: all weapons", "gear / 2x: close doors", "wing config"]);
        assert_eq!((p.sub.as_str(), p.chips[2].mark), ("STEALTH", Some(Mark { on: true, assumed: false })));
        let mut p = ship.clone();
        mark(&mut p, &Facts { armistice: true, doors: Some(false), ..scm.clone() });
        assert_eq!(labels(&p)[..2], ["fire: armistice", "gear / 2x: open doors"]);
        // What the game does not say changes nothing.
        let mut p = ship.clone();
        mark(&mut p, &Facts { nav: Some(false), ..Facts::default() });
        assert_eq!((labels(&p)[1], p.chips[2].mark), ("gear / 2x: all doors", None));
    }

    #[test]
    fn notices_wait_for_what_is_urgent() {
        let foot = panel("ON FOOT", &[("r2", "fire")]);
        let thirst = Facts { notice: Some((0, "Water 18%".into())), ..Facts::default() };
        let mut p = foot.clone();
        mark(&mut p, &thirst);
        assert_eq!((p.pops.len(), p.glow), (1, None));
        let mut p = foot.clone();
        mark(&mut p, &Facts { low: true, drugged: true, ..thirst });
        assert_eq!(p.pops.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Med pen: drug level high"]);
        let mut p = foot;
        let helmet = buttons::bit("l1") | buttons::bit("cross");
        mark(&mut p, &Facts { low: true, notice: Some((helmet, "Helmet off: no air".into())), ..Facts::default() });
        assert_eq!(p.pops.len(), 2);
        assert_eq!(p.glow.unwrap().0 & helmet, helmet);
    }

    #[test]
    fn a_missile_never_points_at_a_button_that_does_something_else() {
        let missile = Facts { missile: true, clears: true, lit: true, nav: Some(false), decoys: Some(24), ..Facts::default() };
        let mut p = panel("MISSILE", &[("square", "decoy"), ("circle", "decouple")]);
        mark(&mut p, &missile);
        assert!(p.alarm && p.glow.is_some_and(|g| g.0 == buttons::bit("square")));
        // R1 held: Square switches the guns there.
        let mut p = Panel { held: buttons::bit("r1"), ..panel("POWER", &[("square", "guns on / off"), ("circle", "shields on / off")]) };
        mark(&mut p, &missile);
        assert_eq!((p.alarm, p.glow, p.pops[0].label.as_str()), (false, None, "Missile! Let go for decoys"));
        let mut p = panel("OPTIONS", &[("square", "right click")]);
        mark(&mut p, &missile);
        assert_eq!((p.glow, p.pops[0].label.as_str()), (None, "Missile!"));
    }

    #[test]
    fn the_options_menu_shows_its_values() {
        let mut p = panel("OPTIONS", &[("cross", "HUD design"), ("up", "HUD up")]);
        mark(&mut p, &Facts { options: vec![("HUD design", "ring".into())], ..Facts::default() });
        assert_eq!(labels(&p), ["HUD design: ring", "HUD up"]);
    }

    #[test]
    fn a_tile_keeps_its_light_whatever_you_call_it() {
        use crate::map::{read, Context, Mapper, Place, OWN};
        // The lights, the decoys and the trigger under names of your own, the lights on another button too.
        let ours = read(OWN).unwrap();
        let ship = |b: &&crate::map::Bind| b.places.iter().any(|p| p == "ship");
        let find = |id: &str| ours.iter().filter(ship).find(|b| b.id == id).unwrap_or_else(|| panic!("{id}"));
        let text: toml::Table = toml::from_str(OWN).unwrap();
        let mut mine = toml::Table::new();
        let mut rows = Vec::new();
        for row in text["bind"].as_array().unwrap() {
            let t = row.get("t").and_then(|t| t.as_str()).unwrap_or_default();
            let mut row = row.as_table().unwrap().clone();
            let new = match t { "lights" => "headlights", "decoy" => "flares", "gear" => "wheels", _ => continue };
            row.insert("t".into(), new.into());
            rows.push(toml::Value::Table(row));
        }
        assert!(rows.len() >= 3);
        mine.insert("bind".into(), toml::Value::Array(rows));
        let mut all = read(&toml::to_string(&mine).unwrap()).unwrap();
        assert!(all.iter().all(|b| ["lights", "decoy", "gear"].contains(&b.id.as_str())), "{:?}", all.iter().map(|b| (&b.label, &b.id)).collect::<Vec<_>>());
        assert_eq!(find("lights").label, "lights");
        all.extend(ours.clone());
        let mut m = Mapper::new(all);
        let place = Place { context: Context::Ship, tags: vec!["flying"], ..Place::default() };
        let mut hud = super::Hud::default();
        let mut p = None;
        for n in 0..40 {
            let t = 1.0 + f64::from(n) * 0.02;
            m.step(t, &crate::pad::Input { sticks: [128; 4], ..Default::default() }, place.clone());
            p = Some(hud.step(t, 0, &m, true, false));
        }
        let mut p = p.unwrap();
        mark(&mut p, &Facts { lights: Some(true), gear: Some(false), decoys: Some(24), nav: Some(false), ..Facts::default() });
        let tile = |label: &str| p.chips.iter().find(|c| c.label.starts_with(label)).unwrap_or_else(|| panic!("{label}: {:?}", p.chips));
        assert!(tile("headlights").mark.is_some_and(|m| m.on) && tile("wheels").mark.is_some_and(|m| !m.on));
        assert_eq!(tile("flares").label, "flares: 24");
        // In NAV the counter goes, by whatever name.
        mark(&mut p, &Facts { nav: Some(true), ..Facts::default() });
        assert!(!p.chips.iter().any(|c| c.label.starts_with("flares")));
    }

    #[test]
    fn the_held_item_pill_goes_when_unused() {
        let mut p = ItemPill::default();
        assert!(p.step(0.0, 7, false, false));
        assert!(p.step(19.0, 7, false, false));
        assert!(!p.step(21.0, 7, false, false), "unused");
        assert!(p.step(22.0, 7, true, false), "a trigger brings it back");
        assert!(!p.step(23.0, 7, false, true), "put away");
        assert!(!p.step(24.0, 7, false, false));
        assert!(p.step(25.0, 8, false, false), "another item");
    }
}
