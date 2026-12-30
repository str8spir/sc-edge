//! The whole way: CIG's own fake game server, their client, this app's reading and engine, the pad's bytes.
use sc_edge::{engine::Engine, feel::Effect, gamelog::Held, item::Kind, layer::Layer, pad, snapshot};
use sc_telemetry_client::{stream, ConnectionStatus, Passphrase};
use sc_telemetry_mock::MockServer;
use sc_telemetry_proto::v1::*;
use std::time::{Duration, Instant};

fn frame(n: u64) -> TelemetryStreamResponse {
    let seated = n >= 40;
    let mut f = TelemetryStreamResponse {
        header: Some(FrameHeader { sequence: n + 1, ..Default::default() }),
        game: Some(GameFrame { state: GameState::InGame as i32, ..Default::default() }),
        actor: Some(ActorFrame {
            vitals: Some(ActorVitals { health: Some(Gauge { current: 100.0, max: 100.0 }), heart_rate: 70.0, ..Default::default() }),
            state: Some(ActorState {
                locomotion: if seated { ActorLocomotionState::Seated } else { ActorLocomotionState::OnFoot } as i32,
                crew_role: if seated { ActorCrewRole::Pilot } else { ActorCrewRole::Unspecified } as i32,
                operator_mode: seated.then_some(ActorOperatorMode::Combat as i32),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    if seated {
        f.vehicle = Some(VehicleFrame {
            state: Some(VehicleState {
                name: "Test ship".into(),
                r#type: VehicleType::Spaceship as i32,
                power: Some(VehiclePowerState { weapons: true, ..Default::default() }),
                shields: Some(VehicleShields { level: if n < 70 { 1.0 } else { 0.5 }, faces: vec![] }),
                flight: Some(VehicleFlight {
                    // The game's own "no value".
                    instruments: Some(VehicleFlightInstruments { radar_altitude: f32::MAX, speed: f32::MAX, g_meter: Some(Gauge { current: f32::MAX, max: 0.0 }), ..Default::default() }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
        });
    }
    f
}

#[tokio::test(flavor = "multi_thread")]
async fn from_the_server_to_the_pad() {
    let mock = MockServer::builder().frames((0..120).map(frame)).interval(Duration::from_millis(20)).passphrase("secret").end_stream().start().await;
    let (senders, mut r) = stream::channels();
    let task = stream::spawn(stream::Dial { addr: mock.addr().to_string(), passphrase: Passphrase::parse("secret").unwrap(), after_rejection: false, fast_until: None }, senders);
    let (mut engine, held) = (Engine::default(), Held { kind: Kind::Sniper, class: "behr_sniper_ballistic_01".into(), ..Held::empty() });
    let start = Instant::now();
    let mut layers: Vec<Layer> = Vec::new();
    let (mut sniper, mut hit, mut quiet) = (false, 0, true);
    while start.elapsed() < Duration::from_secs(6) {
        if tokio::time::timeout(Duration::from_secs(2), r.frames.changed()).await.is_err() {
            break;
        }
        let Some(f) = r.frames.borrow_and_update().clone() else {
            if layers.is_empty() { continue } else { break }
        };
        let step = engine.step(start.elapsed().as_secs_f64(), Some(&snapshot::read(&f)), &held, [0, 0]);
        if layers.last() != Some(&step.layer) {
            layers.push(step.layer);
        }
        let report = pad::report(Some(&step.out), true, 0, false);
        if step.layer == Layer::FootGun {
            sniper |= report[13] == 0x25 && step.out.r2 == (Effect::Break { from: 3, to: 7, force: 8 });
        }
        if step.layer == Layer::Combat {
            let motors = report[5].max(report[6]);
            if f.header.unwrap().sequence > 70 { hit = hit.max(motors) } else { quiet &= motors == 0 }
        }
    }
    task.abort();
    assert_eq!(layers, [Layer::NotInGame, Layer::FootGun, Layer::Combat]);
    assert!(sniper, "the sniper's trigger reached the report");
    assert!(quiet, "missing values shook the pad");
    assert!(hit > 150, "half the shields gone was felt: {hit}");
    // It only listens: no action was ever sent to the game.
    assert!(mock.counters().trigger_calls.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_passphrase_is_said() {
    let mock = MockServer::builder().frames((0..5).map(frame)).passphrase("secret").start().await;
    let (senders, mut r) = stream::channels();
    let task = stream::spawn(stream::Dial { addr: mock.addr().to_string(), passphrase: Passphrase::parse("wrong").unwrap(), after_rejection: false, fast_until: None }, senders);
    let refused = tokio::time::timeout(Duration::from_secs(5), r.status.wait_for(|s| *s == ConnectionStatus::Unauthenticated)).await;
    task.abort();
    assert!(refused.is_ok());
}

#[test]
fn only_the_newest_recordings_stay() {
    let user = std::env::temp_dir().join(format!("sc-edge-thin-{}", std::process::id()));
    let home = sc_edge::home::Home { program: user.clone(), user: user.clone() };
    for (name, recorded) in [("1798650000", true), ("1798650300", true), ("1798650200", true), ("1798650400", false)] {
        let test = home.tests().join(name);
        std::fs::create_dir_all(&test).unwrap();
        std::fs::write(test.join("events.tsv"), "x").unwrap();
        if recorded {
            std::fs::write(test.join("dbox.jsonl"), "x").unwrap();
        }
    }
    home.thin_feeds();
    let has = |name: &str, file: &str| home.tests().join(name).join(file).is_file();
    assert!(!has("1798650000", "dbox.jsonl") && has("1798650200", "dbox.jsonl") && has("1798650300", "dbox.jsonl"));
    assert!(has("1798650000", "events.tsv"), "the rest of a test stays");
    std::fs::remove_dir_all(&user).unwrap();
}
