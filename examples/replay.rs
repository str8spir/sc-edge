//! Runs a recorded session through the situation logic: `replay <session folder>`.
use prost::Message;
use sc_edge::engine::Engine;
use sc_edge::gamelog::{Hand, Held};
use sc_edge::{context, map::Context, snapshot};

fn clock(t: f64) -> String {
    let s = (t as u64 + 2 * 3600) % 86400;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("the session folder"));
    let frames = std::fs::read(dir.join("frames.bin")).unwrap();
    let log = std::fs::read_to_string(dir.join("gamelog.tsv")).unwrap();
    let mut log = log.lines().filter_map(|l| l.split_once('\t')).filter_map(|(t, line)| Some((t.parse::<f64>().ok()?, line))).peekable();
    let (mut hand, mut held) = (Hand::default(), Held::empty());
    let (mut engine, mut seat, mut at, mut before) = (Engine::default(), context::Seat::default(), 0, Context::Safe);
    let (mut told, mut reloads) = (String::new(), 0);
    while at + 12 <= frames.len() {
        let t = f64::from_le_bytes(frames[at..at + 8].try_into().unwrap());
        let n = u32::from_le_bytes(frames[at + 8..at + 12].try_into().unwrap()) as usize;
        let Ok(f) = sc_telemetry_proto::v1::TelemetryStreamResponse::decode(&frames[at + 12..at + 12 + n]) else { break };
        at += 12 + n;
        while log.peek().is_some_and(|(when, _)| *when <= t) {
            hand.line(log.next().unwrap().1);
            held = hand.held();
        }
        if held.reloads != reloads {
            println!("{}  reload", clock(t));
            reloads = held.reloads;
        }
        let mut s = snapshot::read(&f);
        seat.fix(&mut s);
        let step = engine.step(t, Some(&s), &held, [0, 0]);
        let p = context::place(step.layer, Some(&s), held.kind, held.bag != 0, before);
        before = p.context;
        let now = format!("{:7} {}", p.context.tag(), p.tags.join(" "));
        if now != told {
            println!("{}  {now:20} seat={} r2point={:?}", clock(t), s.seat.rsplit_once('_').map_or("", |x| x.0), step.r2_point);
            told = now;
        }
    }
}
