//! The listener the game's D-BOX connector talks to: TLS on this PC only.

use std::collections::HashMap;
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tokio_stream::{wrappers::ReceiverStream, Stream, StreamExt};
use tonic::transport::{server::TcpIncoming, Identity, Server, ServerTlsConfig};
use tonic::{Request, Response, Status, Streaming};

use super::reader::{Event, Value};

#[allow(clippy::all, non_snake_case)]
pub mod proto {
    tonic::include_proto!("dbox.proto.v1");
}
use proto::live_motion_server::{LiveMotion, LiveMotionServer};

/// What the listener passes on.
#[derive(Debug)]
pub enum Said {
    Line(String),
    Event(Event),
}

/// The certificate and key: the folder whose `livemotion.crt` the game's connector has been given.
pub fn certs(folders: &[PathBuf]) -> Option<(Vec<u8>, Vec<u8>)> {
    folders.iter().find_map(|f| Some((std::fs::read(f.join("livemotion.crt")).ok()?, std::fs::read(f.join("livemotion.key")).ok()?)))
}

struct Shared {
    say: Sender<Said>,
    /// Field types and meanings of each event, as the game registers them.
    defs: Mutex<HashMap<u32, Vec<(u32, u32)>>>,
    record: Mutex<Option<std::io::BufWriter<std::fs::File>>>,
    since: Instant,
}

#[derive(Clone)]
struct Feed(Arc<Shared>);

fn now_us() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn value(f: &proto::EventField, kind: u32) -> Value {
    let vector = |v: &proto::XyzStructFloat32| Value::Vector([v.x, v.y, v.z]);
    match kind {
        // The declared type counts: a zero is not sent at all.
        23 => Value::Int(f.data_int32),
        25 => Value::Float(f.data_float32),
        96 => Value::Text(f.data_string.clone()),
        137 => Value::Vector(f.data_float32_xyz.as_ref().map_or([0.0; 3], |v| [v.x, v.y, v.z])),
        _ => f.data_float32_xyz.as_ref().map_or(Value::Other, vector),
    }
}

fn written(v: &Value) -> String {
    let n = |x: f32| if x.is_finite() { x.to_string() } else { "null".into() };
    match v {
        Value::Int(i) => i.to_string(),
        Value::Float(f) => n(*f),
        Value::Text(s) => format!("\"{}\"", s.chars().filter(|c| !c.is_control() && *c != '"' && *c != '\\').collect::<String>()),
        Value::Vector(v) => format!("[{},{},{}]", n(v[0]), n(v[1]), n(v[2])),
        Value::Other => "null".into(),
    }
}

impl Feed {
    fn note(&self, line: &str) {
        if let Some(f) = lock(&self.0.record).as_mut() {
            let _ = writeln!(f, "{{\"t\":{:.4},{line}}}", self.0.since.elapsed().as_secs_f64());
        }
    }

    fn posted(&self, info: &proto::EventInfo) {
        let def = lock(&self.0.defs).get(&info.event_key).cloned().unwrap_or_default();
        for data in &info.event_data {
            let fields: Vec<(u32, Value)> = data.event_field.iter().zip(&def).map(|(f, &(kind, meaning))| (meaning, value(f, kind))).collect();
            let text: Vec<String> = fields.iter().map(|(m, v)| format!("\"{m}\":{}", written(v))).collect();
            self.note(&format!("\"e\":{},\"m\":{{{}}}", info.event_key, text.join(",")));
            let _ = self.0.say.send(Said::Event(Event { key: info.event_key, fields }));
        }
    }

    fn answer(&self, r: proto::LiveMotionRequest) -> proto::LiveMotionResponse {
        let mut a = proto::LiveMotionResponse {
            client_id: r.client_info.as_ref().map(|c| c.client_id.clone()).unwrap_or_default(),
            request_id: r.request_id,
            timestamp: now_us(),
            ..Default::default()
        };
        if let Some(i) = &r.initialize {
            let line = format!("D-BOX: the game said hello ({} {}).", i.app_key, i.app_version);
            self.note(&format!("\"hello\":{}", written(&Value::Text(i.app_key.clone()))));
            let _ = self.0.say.send(Said::Line(line));
        }
        if let Some(d) = r.register_event.as_ref().and_then(|p| p.event_definition.as_ref()) {
            let fields: Vec<(u32, u32)> = d.field_def.iter().map(|f| (f.r#type, f.meaning)).collect();
            self.note(&format!("\"register\":{},\"fields\":\"{:?}\"", d.event_key, fields));
            lock(&self.0.defs).insert(d.event_key, fields);
        }
        for info in [
            r.post_event.as_ref().and_then(|p| p.event_info.as_ref()),
            r.post_event_to_session.as_ref().and_then(|p| p.event_info.as_ref()),
            r.post_events.as_ref().and_then(|p| p.event_info.as_ref()),
            r.post_events_to_session.as_ref().and_then(|p| p.event_info.as_ref()),
        ]
        .into_iter()
        .flatten()
        {
            self.posted(info);
        }
        let buffered = r.post_events.as_ref().map(|p| p.event_buffered_count).or_else(|| r.post_events_to_session.as_ref().map(|p| p.event_buffered_count));
        if let Some(event_buffered_count) = buffered {
            a.post_events_reply = Some(proto::PostEventsReply { live_motion_result: 0, event_buffered_count });
        } else if let Some(h) = &r.heartbeat {
            a.heartbeat_response = Some(proto::HeartbeatResponse { server_timestamp: now_us(), client_timestamp: h.client_timestamp, connected_clients: 1 });
            if let Some(f) = lock(&self.0.record).as_mut() {
                let _ = f.flush();
            }
        } else {
            a.reply = Some(proto::Reply { live_motion_result: 0 });
        }
        a
    }
}

#[tonic::async_trait]
impl LiveMotion for Feed {
    async fn get_identification(&self, _: Request<proto::IdentificationRequest>) -> Result<Response<proto::IdentificationResponse>, Status> {
        use proto::ClientType::{Default as Plain, LiveMotionGame, UniversalHaptiCode};
        Ok(Response::new(proto::IdentificationResponse {
            server_id: "sc-edge".into(),
            server_name: "D-BOX Motion Engine".into(),
            server_version: "6.12.0".into(),
            supported_client_types: [Plain, UniversalHaptiCode, LiveMotionGame].map(|t| t as i32).to_vec(),
            single_client_mode: false,
            current_client_count: 0,
        }))
    }

    type LiveMotionStreamStream = Pin<Box<dyn Stream<Item = Result<proto::LiveMotionResponse, Status>> + Send>>;

    async fn live_motion_stream(&self, request: Request<Streaming<proto::LiveMotionRequest>>) -> Result<Response<Self::LiveMotionStreamStream>, Status> {
        let mut requests = request.into_inner();
        let feed = self.clone();
        let (answers, out) = tokio::sync::mpsc::channel(256);
        tokio::spawn(async move {
            let _ = feed.0.say.send(Said::Line("D-BOX: the game connected.".into()));
            while let Some(Ok(r)) = requests.next().await {
                if answers.send(Ok(feed.answer(r))).await.is_err() {
                    break;
                }
            }
            if let Some(f) = lock(&feed.0.record).as_mut() {
                let _ = f.flush();
            }
            let _ = feed.0.say.send(Said::Line("D-BOX: the game let go.".into()));
        });
        Ok(Response::new(Box::pin(ReceiverStream::new(out))))
    }
}

/// Deletes this program's own recordings in `dir`, "dbox-<seconds>.jsonl", but for the newest `keep`.
pub fn thin(dir: &Path, keep: usize) {
    let mut all: Vec<(u64, std::path::PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some((name.strip_prefix("dbox-")?.strip_suffix(".jsonl")?.parse().ok()?, e.path()))
        })
        .collect();
    all.sort();
    for (_, old) in all.iter().rev().skip(keep) {
        let _ = std::fs::remove_file(old);
    }
}

/// Listens on 127.0.0.1 until the runtime ends. Call inside a tokio runtime. All events go to `record`.
pub fn start(port: u16, (cert, key): (Vec<u8>, Vec<u8>), record: Option<&Path>, say: Sender<Said>) -> Result<SocketAddr, String> {
    let at = SocketAddr::from(([127, 0, 0, 1], port));
    let incoming = TcpIncoming::bind(at).map_err(|e| format!("port {port} cannot be opened ({e}); is another receiver running?"))?;
    let at = incoming.local_addr().map_err(|e| e.to_string())?;
    let tls = ServerTlsConfig::new().identity(Identity::from_pem(cert, key));
    let record = record.and_then(|p| std::fs::File::create(p).ok()).map(std::io::BufWriter::new);
    let feed = Feed(Arc::new(Shared { say: say.clone(), defs: Mutex::default(), record: Mutex::new(record), since: Instant::now() }));
    let server = Server::builder().tls_config(tls).map_err(|e| format!("the D-BOX certificate is not usable: {e}"))?.add_service(LiveMotionServer::new(feed));
    tokio::spawn(async move {
        if let Err(e) = server.serve_with_incoming(incoming).await {
            let _ = say.send(Said::Line(format!("D-BOX: the listener stopped: {e}")));
        }
    });
    Ok(at)
}
