//! A fake game to try the program against, on CIG's own test server:
//! cargo run --example fakegame -- <folder for Game.log>
//! Prints its address; the passphrase is "test". On foot for 8 s (with items drawn in Game.log), then in a ship.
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

#[tokio::main]
async fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder for Game.log"));
    let mock = MockServer::builder().frames((0..360).map(frame)).interval(Duration::from_millis(50)).passphrase("test")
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
        if port != "module_attach" {
            tokio::time::sleep(Duration::from_millis(1200)).await;
        }
        let now = std::process::Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%S.%3NZ"]).output().unwrap().stdout;
        writeln!(log, "<{}> [Notice] <AttachmentReceived> Player[Pilot] Attachment[{class}_{id}, {class}, {id}] Status[persistent] Port[{port}] Elapsed[1.0]", String::from_utf8_lossy(&now).trim()).unwrap();
    }
    tokio::time::sleep(Duration::from_secs(16)).await;
    println!("actions the program sent to the game: {}", mock.counters().trigger_calls.len());
}
