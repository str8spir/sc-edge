//! Commands the game takes by name, over its own action service: no key goes out, so nothing can clash
//! with a binding of yours. Each one starts with a press of yours. What the game does not list, or refuses,
//! goes out as its key as before.

use crate::map::Act;
use sc_telemetry_client::{trigger_game_action, Link};
use sc_telemetry_proto::v1::{TriggerGameActionStatus as Status, TriggerableAction};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// What the app asks for by name, in the words of the settings window. The names are the game's.
pub const COMMANDS: &[(&str, &str)] = &[
    ("v_toggle_landing_system", "Landing gear"),
    ("v_lights", "Lights"),
    ("v_light_amplification_toggle", "Lamp (light amplification)"),
    ("v_toggle_all_doors", "All doors"),
    ("v_atc_loading_area_request", "Request hangar"),
    ("v_transform_cycle", "Wing shape"),
    ("v_vtol_toggle", "VTOL"),
    ("v_flightready", "Flight ready"),
    ("v_power_toggle", "All power"),
    ("v_power_toggle_thrusters", "Engines power"),
    ("v_power_toggle_shields", "Shields power"),
    ("v_power_toggle_weapons", "Guns power"),
    ("v_master_mode_cycle", "Master mode, SCM or NAV"),
    ("v_weapon_pip_toggle_lead_lag", "Lead or lag pips"),
    ("v_weapon_staggered_fire_toggle", "Staggered fire"),
    ("v_weapon_pip_prec_line_toggle", "Precision lines"),
    ("v_ifcs_toggle_esp", "Aim assist (ESP)"),
    ("v_ifcs_gravity_compensation_toggle", "Gravity hold"),
    ("v_ifcs_proximity_assist_toggle", "Proximity assist"),
];

/// What only your voice asks for by name, with the command above whose switch counts for it; without one it is always
/// on. Each sets one state, whatever it was before.
pub const SPOKEN: &[(&str, &str)] = &[
    ("v_deploy_landing_system", "v_toggle_landing_system"),
    ("v_retract_landing_system", "v_toggle_landing_system"),
    ("v_lights_on", "v_lights"),
    ("v_lights_off", "v_lights"),
    ("v_open_all_doors", "v_toggle_all_doors"),
    ("v_close_all_doors", "v_toggle_all_doors"),
    ("v_power_set_on", "v_power_toggle"),
    ("v_power_set_off", "v_power_toggle"),
    ("v_power_set_thrusters_on", "v_power_toggle_thrusters"),
    ("v_power_set_thrusters_off", "v_power_toggle_thrusters"),
    ("v_power_set_shields_on", "v_power_toggle_shields"),
    ("v_power_set_shields_off", "v_power_toggle_shields"),
    ("v_power_set_weapons_on", "v_power_toggle_weapons"),
    ("v_power_set_weapons_off", "v_power_toggle_weapons"),
    ("v_master_mode_set_nav", "v_master_mode_cycle"),
    ("v_master_mode_set_scm", "v_master_mode_cycle"),
    ("v_transform_deploy", "v_transform_cycle"),
    ("v_transform_retract", "v_transform_cycle"),
    ("v_vtol_on", "v_vtol_toggle"),
    ("v_vtol_off", "v_vtol_toggle"),
    ("v_set_scan_mode", ""),
    ("v_toggle_docking_request", ""),
    ("v_target_hail", ""),
    ("v_enter_remote_turret_1", ""),
    ("v_enter_remote_turret_2", ""),
];

pub fn title(cmd: &str) -> &str {
    COMMANDS.iter().find(|c| c.0 == cmd).map_or(cmd, |c| c.1)
}

/// A key that comes later than this after your press would be a surprise.
const LATE: Duration = Duration::from_millis(500);
/// Refused this often in a row, a command goes out as its key until the game is there anew.
const ENOUGH: u32 = 2;

struct Answer {
    name: String,
    /// What to press instead; `None` for a try from the settings window.
    act: Option<Act>,
    said: Result<Status, String>,
    took: Duration,
}

/// What became of a command.
#[derive(Debug, PartialEq)]
pub struct News {
    pub line: String,
    pub name: String,
    /// The command's key, to be pressed now in its place.
    pub instead: Option<Act>,
}

pub struct Service {
    link: watch::Receiver<Option<Link>>,
    listed: watch::Receiver<Option<Arc<[TriggerableAction]>>>,
    on: tokio::runtime::Handle,
    to: Sender<Answer>,
    from: Receiver<Answer>,
    /// Refusals in a row.
    refused: HashMap<String, u32>,
    /// The last answer to each, for the settings window.
    pub last: HashMap<String, String>,
}

impl Service {
    pub fn new(link: watch::Receiver<Option<Link>>, listed: watch::Receiver<Option<Arc<[TriggerableAction]>>>, on: tokio::runtime::Handle) -> Self {
        let (to, from) = channel();
        Service { link, listed, on, to, from, refused: HashMap::new(), last: HashMap::new() }
    }

    /// The names the game takes now, or `None` when there is no session.
    fn list(&self) -> Option<HashSet<String>> {
        self.listed.borrow().as_ref().map(|l| l.iter().map(|a| a.action_name.clone()).collect())
    }

    /// Of the app's commands those the game takes now, that are switched on and have not failed.
    pub fn ready(&mut self, on: impl Fn(&str) -> bool) -> HashSet<String> {
        let Some(list) = self.list() else {
            self.refused.clear();
            return HashSet::new();
        };
        let works = |c: &str| self.refused.get(c).is_none_or(|n| *n < ENOUGH);
        let all = COMMANDS.iter().map(|c| (c.0, c.0)).chain(SPOKEN.iter().copied());
        all.filter(|(c, switch)| list.contains(*c) && works(c) && (switch.is_empty() || on(switch))).map(|c| c.0.to_owned()).collect()
    }

    /// Asks the game for it. The answer comes with `news`.
    pub fn send(&mut self, name: String, act: Option<Act>) {
        let Some(link) = self.link.borrow().clone() else {
            let _ = self.to.send(Answer { name, act, said: Err("the game is not there".to_owned()), took: Duration::ZERO });
            return;
        };
        let to = self.to.clone();
        self.on.spawn(async move {
            let asked = Instant::now();
            let said = trigger_game_action(&link, &name, None).await.map_err(|e| e.to_string());
            let _ = to.send(Answer { name, act, said, took: asked.elapsed() });
        });
    }

    pub fn news(&mut self) -> Vec<News> {
        self.from.try_iter().collect::<Vec<_>>().into_iter().map(|a| self.judge(a)).collect()
    }

    fn judge(&mut self, a: Answer) -> News {
        let (word, key) = match &a.said {
            Ok(Status::Ok) => ("the game took it", false),
            // Pressed twice in a hurry, or the game takes nothing now: its key would do no better.
            Ok(Status::RateLimited) => ("too soon after the last one", false),
            Ok(Status::Filtered) => ("the game takes no such command now", false),
            Ok(Status::MapInactive) => ("not possible here", true),
            Ok(Status::UnknownAction) => ("the game does not know it", true),
            Ok(_) => ("the game refused it", true),
            Err(e) => (e.as_str(), true),
        };
        let mut line = format!("{}: {word} ({} ms)", title(&a.name), a.took.as_millis());
        self.last.insert(a.name.clone(), word.to_owned());
        if matches!(a.said, Ok(Status::Ok)) {
            self.refused.remove(&a.name);
        } else if key && !matches!(a.said, Ok(Status::MapInactive)) {
            *self.refused.entry(a.name.clone()).or_default() += 1;
        }
        let instead = a.act.filter(|act| key && a.took < LATE && *act != Act::Nothing);
        if instead.is_some() {
            line += ", so its key is pressed";
        }
        News { line, name: a.name, instead }
    }
}
