//! Which controller layer fits. In step 1 it is only shown.

use crate::item::Kind;
use crate::snapshot::{Mode, Place, Quantum, Role, Snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    NotInGame,
    Menu,
    Down,
    Foot,
    FootGun,
    FootMedical,
    FootTractor,
    FootTool,
    Eva,
    Passenger,
    Flying,
    Combat,
    Missile,
    Turret,
    Scanning,
    Mining,
    Salvage,
    Refuel,
    Quantum,
    Landed,
    Driving,
}

impl Layer {
    pub fn name(self) -> &'static str {
        use Layer::*;
        match self {
            NotInGame => "Not in the game",
            Menu => "Menu",
            Down => "Down",
            Foot => "On foot",
            FootGun => "On foot: weapon",
            FootMedical => "On foot: medical",
            FootTractor => "On foot: tractor beam",
            FootTool => "On foot: tool",
            Eva => "Zero-G",
            Passenger => "Seated",
            Flying => "Flying",
            Combat => "Dogfight",
            Missile => "Missiles",
            Turret => "Turret",
            Scanning => "Scanning",
            Mining => "Mining",
            Salvage => "Salvage",
            Refuel => "Refuel",
            Quantum => "Quantum",
            Landed => "Landed",
            Driving => "Driving",
        }
    }

    pub fn on_foot(self) -> bool {
        use Layer::*;
        matches!(self, Foot | FootGun | FootMedical | FootTractor | FootTool | Eva)
    }
}

pub fn of(s: &Snapshot, held: Kind) -> Layer {
    if !s.in_game {
        return Layer::NotInGame;
    }
    // The game sends no death: down and dead are a health of 0.
    if s.health == Some(0.0) {
        return Layer::Down;
    }
    if s.menu {
        return Layer::Menu;
    }
    match s.place {
        Place::Eva => return Layer::Eva,
        Place::Foot => {
            return match held {
                k if k.is_gun() => Layer::FootGun,
                Kind::Medical => Layer::FootMedical,
                Kind::Tractor => Layer::FootTractor,
                Kind::Salvage | Kind::Mining | Kind::Cutter | Kind::Extinguisher | Kind::Tool => Layer::FootTool,
                _ => Layer::Foot,
            }
        }
        Place::Seat => {}
    }
    let mode = Mode::try_from(s.mode).unwrap_or(Mode::Unspecified);
    if s.role == Role::Gunner as i32 || mode == Mode::Turret || crate::context::turret_seat(&s.seat) {
        return Layer::Turret;
    }
    // A ground vehicle may send nothing but its seat's name (the Ursa does).
    if crate::context::ground_seat(&s.seat) {
        return Layer::Driving;
    }
    // Its data comes some seconds after sitting down, and never for a mere seat.
    let Some(ship) = &s.ship else { return if s.seat.contains("Pilot") { Layer::Flying } else { Layer::Passenger } };
    if ship.quantum == Quantum::Traveling as i32 {
        return Layer::Quantum;
    }
    match mode {
        Mode::Missile => return Layer::Missile,
        Mode::Mining => return Layer::Mining,
        Mode::Salvage => return Layer::Salvage,
        Mode::Refuel => return Layer::Refuel,
        Mode::Scanning => return Layer::Scanning,
        _ => {}
    }
    if ship.ground && !ship.hover {
        return Layer::Driving;
    }
    if ship.landed {
        return Layer::Landed;
    }
    match mode {
        Mode::Combat => Layer::Combat,
        Mode::QuantumNavigation => Layer::Quantum,
        _ => Layer::Flying,
    }
}

/// Holds a new layer back until it has stood for a moment: at a ship's door the game switches
/// between on foot and zero-G many times a second, and a new seat's first frame can be stale.
pub struct Steady {
    pub now: Layer,
    next: Option<(Layer, f64)>,
}

impl Default for Steady {
    fn default() -> Self {
        Steady { now: Layer::NotInGame, next: None }
    }
}

impl Steady {
    pub fn step(&mut self, seen: Layer, t: f64) -> Layer {
        if seen == self.now {
            self.next = None;
            return self.now;
        }
        let door = |l: Layer| l == Layer::Eva;
        let wait = if self.now.on_foot() && seen.on_foot() && (door(seen) || door(self.now)) {
            1.5
        } else if self.now.on_foot() && seen.on_foot() {
            // The item in hand is certain.
            0.0
        } else {
            0.15
        };
        // Each other layer has to stand by itself.
        let since = match self.next {
            Some((next, since)) if next == seen => since,
            _ => t,
        };
        self.next = Some((seen, since));
        if t - since >= wait {
            self.now = seen;
            self.next = None;
        }
        self.now
    }
}
