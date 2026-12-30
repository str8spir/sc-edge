//! The situation, from the game's data: which set of buttons applies.

use crate::item::Kind;
use crate::layer::Layer;
use crate::map::{Context, Place};
use crate::snapshot::{self, Snapshot};

/// Parts of the seat names of things that drive on the ground.
const GROUND: [&str; 15] = ["rover", "ursa", "cyclone", "ptv", "stv", "roc", "nova", "ballista", "spartan", "centurion", "mule", "lynx", "mtc", "storm", "mdc"];

pub fn ground_seat(name: &str) -> bool {
    name.to_ascii_lowercase().split('_').any(|part| GROUND.contains(&part))
}

pub fn turret_seat(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("gunner") || n.contains("turret")
}

/// Leaving a seat, the game takes the role away some 5 s before it says "on foot".
#[derive(Default)]
pub struct Seat {
    name: String,
    had_role: bool,
}

impl Seat {
    pub fn fix(&mut self, s: &mut Snapshot) {
        if s.place != snapshot::Place::Seat || s.seat != self.name {
            (self.name, self.had_role) = (s.seat.clone(), false);
        }
        if s.place == snapshot::Place::Seat {
            if s.role != 0 {
                self.had_role = true;
            } else if self.had_role {
                s.place = snapshot::Place::Foot;
                s.ship = None;
                s.seat.clear();
                s.mode = 0;
            }
        }
    }
}

/// `before` stays for a menu opened in a seat: the game can say "menu" for long stretches of driving.
pub fn place(layer: Layer, s: Option<&Snapshot>, held: Kind, inventory: bool, before: Context) -> Place {
    use Layer::*;
    if s.is_none() {
        return Place::default();
    }
    let context = match layer {
        NotInGame | Down => Context::Safe,
        Menu => match before {
            Context::Ship | Context::Turret | Context::Car | Context::Seated => before,
            _ => Context::Menu,
        },
        Foot | FootGun | FootMedical | FootTractor | FootTool => Context::Foot,
        Eva => Context::Eva,
        Turret => Context::Turret,
        Driving => Context::Car,
        Passenger => Context::Seated,
        Flying | Combat | Missile | Scanning | Mining | Salvage | Refuel | Quantum | Landed => Context::Ship,
    };
    // The game's data says nothing about its screens; its log does say when the inventory is up.
    if inventory && !matches!(context, Context::Safe | Context::Menu) {
        return Place { context: Context::Bag, ..Place::default() };
    }
    let mut tags = Vec::new();
    if matches!(context, Context::Foot | Context::Eva) {
        match held {
            k if k.is_gun() => tags.push("weapon"),
            Kind::Medical => tags.push("medical"),
            Kind::Tractor => tags.push("tractor"),
            Kind::Salvage | Kind::Mining | Kind::Cutter | Kind::Extinguisher | Kind::Tool => tags.push("tool"),
            Kind::Melee => tags.push("melee"),
            Kind::Grenade => tags.push("grenade"),
            Kind::Injector => tags.push("pen"),
            Kind::Other => tags.push("item"),
            // Nothing held: the touchpad opens the inventory, which it does not with something in hand.
            Kind::Empty => tags.push("hands"),
            _ => {}
        }
    }
    if context == Context::Ship && s.is_some_and(|s| s.ship.is_some()) {
        tags.extend(match layer {
            Landed => Some("landed"),
            Flying | Combat => Some("flying"),
            Missile => Some("missiles"),
            Scanning => Some("scanning"),
            Mining => Some("mining"),
            Salvage => Some("salvage"),
            // SCM and NAV show the same ship HUD.
            _ => None,
        });
    }
    Place { context, tags, ..Place::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seats_by_name() {
        assert!(ground_seat("RSI_Ursa_Rover_SCItem_Seat_Pilot_1045921596979"));
        assert!(ground_seat("GRIN_ROC_Seat_Pilot_1"));
        assert!(!ground_seat("MISC_Razor_Seat_Pilot_1045539753549"));
        assert!(turret_seat("RSI_Galaxy_Gunner_SeatDashboard_1010359210122"));
        assert!(!turret_seat("RSI_Galaxy_CoPilot_SeatDashboard_1010359210113"));
    }
}
