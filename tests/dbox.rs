//! A stand-in for the game's D-BOX connector: TLS, hello, registered events, posts.
use sc_edge::dbox::server::{self, proto, Said};
use sc_edge::dbox::{Cue, Reader};
use tonic::transport::{Certificate, Channel, ClientTlsConfig};

#[tokio::test]
async fn a_game_that_posts_a_shot_is_heard() {
    // A throwaway certificate, made for this test only.
    let cert = include_bytes!("dbox/test.crt").to_vec();
    let key = include_bytes!("dbox/test.key").to_vec();
    let (say, heard) = std::sync::mpsc::channel();
    let record = std::env::temp_dir().join(format!("sc-edge-dbox-{}.jsonl", std::process::id()));
    let (at, feed) = server::start(0, (cert.clone(), key), say).unwrap();
    feed.record(Some(&record));
    let tls = ClientTlsConfig::new().ca_certificate(Certificate::from_pem(cert)).domain_name("LiveMotionComm");
    let channel = Channel::from_shared(format!("https://{at}")).unwrap().tls_config(tls).unwrap().connect().await.unwrap();
    let mut client = proto::live_motion_client::LiveMotionClient::new(channel);
    let who = client.get_identification(proto::IdentificationRequest::default()).await.unwrap().into_inner();
    assert_eq!(who.supported_client_types, [0, 1, 2]);

    let field = |r#type, meaning| proto::FieldDefinition { r#type, meaning, ..Default::default() };
    let register = proto::LiveMotionRequest {
        request_id: 1,
        register_event: Some(proto::RegisterEventParam {
            event_definition: Some(proto::EventDefinition { event_key: 13, field_def: vec![field(137, 38), field(23, 42)], ..Default::default() }),
        }),
        ..Default::default()
    };
    let shot = proto::EventData {
        event_field: vec![
            proto::EventField { data_float32_xyz: Some(proto::XyzStructFloat32 { x: 0.0, y: -0.06, z: 0.0 }), ..Default::default() },
            proto::EventField { data_int32: 1, ..Default::default() },
        ],
    };
    let post = proto::LiveMotionRequest {
        request_id: 2,
        post_events: Some(proto::PostEventsParam { event_info: Some(proto::EventInfo { event_key: 13, event_data: vec![shot], ..Default::default() }), event_buffered_count: 7 }),
        ..Default::default()
    };
    let mut answers = client.live_motion_stream(tokio_stream::iter([register, post])).await.unwrap().into_inner();
    assert_eq!(answers.message().await.unwrap().unwrap().reply.unwrap().live_motion_result, 0);
    let second = answers.message().await.unwrap().unwrap();
    assert_eq!((second.request_id, second.post_events_reply.unwrap().event_buffered_count), (2, 7));
    assert!(answers.message().await.unwrap().is_none());

    let (mut reader, mut cues) = (Reader::default(), Vec::new());
    for said in heard.try_iter() {
        if let Said::Event(e) = said {
            reader.read(&e, 0.0, &mut cues);
        }
    }
    assert!(matches!(cues[..], [Cue::Grip(true), Cue::Shot(s)] if s == 1.0), "{cues:?}");
    let written = std::fs::read_to_string(&record).unwrap();
    assert!(written.contains("\"e\":13,\"m\":{\"38\":[0,-0.06,0],\"42\":1}"), "{written}");
    let _ = std::fs::remove_file(record);
}
