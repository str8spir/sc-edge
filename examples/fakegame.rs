//! A fake game to try the program against, on CIG's own test server:
//! cargo run --example fakegame -- <folder for Game.log>
//! Prints its address; the passphrase is "test". On foot for 8 s (with items drawn in Game.log), then in a ship.
//! With "fight": from 2 s on in a ship's seat, a missile from 6 to 9 s, hits at 10, 11 and 12 s, and up at 14 s.
//! With "fly": a contract, and from 2 s on a whole short flight, from cold and dark to parked again.
use sc_telemetry_mock::MockServer;
use sc_telemetry_proto::v1::*;
use std::{io::Write, time::Duration};

fn frame(n: u64) -> TelemetryStreamResponse {
    let seated = n >= 160;
    TelemetryStreamResponse {
        header: Some(FrameHeader { sequence: n + 1, ..Default::default() }),
        game: Some(GameFrame { state: GameState::InGame as i32, ..Default::default() }),
        actor: Some(ActorFrame {
            vitals: Some(ActorVitals { health: Some(Gauge { current: 100.0, max: 100.0 }), heart_rate: 70.0, ..Default::default() }),
            state: Some(ActorState {
                locomotion: if seated { ActorLocomotionState::Seated } else { ActorLocomotionState::OnFoot } as i32,
                operator_mode: seated.then_some(ActorOperatorMode::Combat as i32),
                ..Default::default()
            }),
            ..Default::default()
        }),
        vehicle: (n >= 180).then(|| VehicleFrame {
            state: Some(VehicleState {
                name: "Fake Gladius".into(),
                r#type: VehicleType::Spaceship as i32,
                power: Some(VehiclePowerState { weapons: true, ..Default::default() }),
                shields: Some(VehicleShields { level: 1.0 - (n - 180) as f32 / 400.0, faces: vec![] }),
                ..Default::default()
            }),
        }),
        ..Default::default()
    }
}

/// The flight, at 20 frames a second: power, doors, shields, up, gear, down again, gear, ground, power off.
fn flight(n: u64) -> TelemetryStreamResponse {
    let t = n as f32 / 20.0;
    let k = |a: f32, b: f32| ((t - a) / (b - a)).clamp(0.0, 1.0);
    let mut f = frame(if t < 2.0 { 0 } else { 200 });
    f.header = Some(FrameHeader { sequence: n + 1, ..Default::default() });
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    if let Some(state) = f.actor.as_mut().and_then(|a| a.state.as_mut()) {
        let details = ContractDetails { contract_id: "1".into(), title: "Direct Delivery".into(), current_objective: Some(ContractObjective { text: "Deliver 3/5 boxes to Area18".into() }), objectives_completed: 1, objectives_total: 4, ends_at_unix_ms: Some(now + 46 * 60_000), ..Default::default() };
        state.tracked_contract = Some(ActorContract { revision: 1, details: (n < 5).then_some(details) });
    }
    let Some(v) = f.vehicle.as_mut().and_then(|v| v.state.as_mut()) else { return f };
    let landed = !(6.0..22.0).contains(&t);
    let on = (3.0..24.0).contains(&t);
    (v.class_name, v.health) = ("AEGS_Gladius".into(), Some(1.0));
    v.doors = Some(VehicleDoorState { open_state: if t < 4.0 || t > 25.0 { vehicle_door_state::DoorOpenState::Opened } else { vehicle_door_state::DoorOpenState::Closed } as i32, ..Default::default() });
    v.power = Some(VehiclePowerState { powerplants: on, engines: on, weapons: on, shield_generators: on && t > 5.0, shield_emitters: on && t > 5.0, ..Default::default() });
    v.shields = Some(VehicleShields { level: 1.0, faces: vec![] });
    v.master_mode = Some(VehicleMasterModeState { mode: 2, spooled: true });
    let height = if t < 12.0 { 3.6 + 600.0 * k(6.0, 10.0).powi(2) } else { 3.6 + 146.0 * (1.0 - k(12.0, 22.0)) };
    v.flight = Some(VehicleFlight {
        state: Some(VehicleFlightState { is_landed: landed, gear: Some(if (8.0..17.0).contains(&t) { VehicleComponentDeploymentState::Retracted } else { VehicleComponentDeploymentState::Deployed } as i32), ..Default::default() }),
        instruments: Some(VehicleFlightInstruments { speed: if landed { 0.0 } else if t < 12.0 { 90.0 } else { 15.0 }, hydrogen_fuel: 0.6, radar_altitude: height, vertical_speed_indicator: if (12.0..22.0).contains(&t) { -14.6 } else { 0.0 }, ..Default::default() }),
        ..Default::default()
    });
    f
}

/// The flight's ship in the air, under fire.
fn fight(n: u64) -> TelemetryStreamResponse {
    let t = n as f32 / 20.0;
    let mut f = flight(if (2.0..14.0).contains(&t) { 220 } else { 0 });
    f.header = Some(FrameHeader { sequence: n + 1, ..Default::default() });
    let decoys = 24 - u32::from(t >= 7.0) - u32::from(t >= 8.0);
    if f.vehicle.is_none() {
        return f;
    }
    let kind = countermeasures::CountermeasureType::Decoy as i32;
    f.weapons = Some(WeaponsFrame { preset_name: "All Weapons".into(), countermeasures: vec![Countermeasures { r#type: kind, amount: decoys, ..Default::default() }, Countermeasures { r#type: countermeasures::CountermeasureType::Noise as i32, amount: 4, ..Default::default() }], ..Default::default() });
    let Some(v) = f.vehicle.as_mut().and_then(|v| v.state.as_mut()) else { return f };
    let misl = if (6.0..9.0).contains(&t) { vehicle_annunciator::AnnunciatorState::MajorFlashing } else { vehicle_annunciator::AnnunciatorState::Nominal } as i32;
    v.annunciators = Some(VehicleAnnunciator { misl, ..Default::default() });
    v.shields = Some(VehicleShields { level: if t < 10.0 { 1.0 } else if t < 11.0 { 0.62 } else if t < 12.0 { 0.26 } else { 0.0 }, faces: vec![] });
    v.health = Some(if t < 12.0 { 1.0 } else { 0.78 });
    f
}

#[tokio::main]
async fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder for Game.log"));
    let word = std::env::args().nth(2).unwrap_or_default();
    let (fly, fights) = (word == "fly" || word == "fight", word == "fight");
    let frames: Vec<_> = if fights { (0..320).map(fight).collect() } else if fly { (0..600).map(flight).collect() } else { (0..360).map(frame).collect() };
    let mock = MockServer::builder().frames(frames).interval(Duration::from_millis(50)).passphrase("test")
        .actions(["v_lights", "v_toggle_landing_system", "v_master_mode_cycle", "v_eject"].map(|a| (a, "ship")))
        .trigger_status_for("v_lights", TriggerGameActionStatus::Failed)
        .end_stream().start().await;
    println!("{}", mock.addr());
    let mut log = std::fs::File::create(dir.join("Game.log")).unwrap();
    writeln!(log, "Log started").unwrap();
    mock.wait_for_stream_opens(1, Duration::from_secs(40)).await;
    for (class, id, port) in [
        ("behr_rifle_ballistic_03_tint03", 1, "weapon_attach_hand_right"),
        ("behr_rifle_ballistic_03_tint03", 1, "wep_stocked_3"),
        ("crlf_medgun_01_red01", 2, "weapon_attach_hand_right"),
        ("crlf_medgun_01_red01", 2, "wep_sidearm"),
        ("grin_multitool_01_orange01", 3, "weapon_attach_hand_right"),
        ("grin_multitool_01_tractorbeam", 4, "module_attach"),
    ] {
        if fly {
            break;
        }
        if port != "module_attach" {
            tokio::time::sleep(Duration::from_millis(1200)).await;
        }
        let now = std::process::Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%S.%3NZ"]).output().unwrap().stdout;
        writeln!(log, "<{}> [Notice] <AttachmentReceived> Player[Pilot] Attachment[{class}_{id}, {class}, {id}] Status[persistent] Port[{port}] Elapsed[1.0]", String::from_utf8_lossy(&now).trim()).unwrap();
    }
    tokio::time::sleep(Duration::from_secs(if fly && !fights { 29 } else { 16 })).await;
    println!("actions the program sent to the game: {}", mock.counters().trigger_calls.len());
}
