//! Runs a recorded session through the situation logic: `replay <session folder>`; with `ground` after it only what is
//! made of the ground: landings, their scores, and calls to pull up.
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
    let ground = std::env::args().nth(2).is_some_and(|a| a == "ground");
    let (mut score, mut calls, mut near, mut flown, mut ticks) = (sc_edge::landing::Score::default(), None::<f64>, false, 0.0, 0);
    let (mut last, mut touched) = (0.0, false);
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
        if ground {
            if let Some(v) = &s.ship {
                flown += if v.landed || t - last > 1.0 { 0.0 } else { t - last };
                ticks += usize::from(engine.landing_tick);
                if engine.pull_up.is_some() != calls.is_some() {
                    match calls.take() {
                        Some(since) => println!("{}  quiet again after {:.1} s", clock(t), t - since),
                        None => {
                            println!("{}  PULL UP {:.1} s: {:?} m, sinking {:.1}, speed {:.0}, gear {:?}, {}", clock(t), engine.pull_up.unwrap(), v.height, v.fall, v.speed, v.gear, v.class);
                            calls = Some(t);
                        }
                    }
                }
                if engine.approach.is_some() != near {
                    near = !near;
                    println!("{}  {} {:?} m, {ticks} ticks", clock(t), if near { "landing from" } else { "landing over at" }, v.height);
                    ticks = 0;
                }
            }
            let touch = score.step(t, s.ship.as_ref());
            if touch.is_some() != touched {
                touched = !touched;
                if let Some(d) = touch {
                    println!("{}  down: {:.1} m/s, {}", clock(t), d.sink, d.stars().1);
                }
            }
            last = t;
            continue;
        }
        let p = context::place(step.layer, Some(&s), held.kind, held.bag != 0, before);
        before = p.context;
        let now = format!("{:7} {}", p.context.tag(), p.tags.join(" "));
        if now != told {
            println!("{}  {now:20} seat={} r2point={:?}", clock(t), s.seat.rsplit_once('_').map_or("", |x| x.0), step.r2_point);
            told = now;
        }
    }
    if ground {
        println!("{:.0} minutes in the air", flown / 60.0);
    }
}
