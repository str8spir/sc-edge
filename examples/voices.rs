//! Packs a voice's lines for the co-pilot: cargo run --example voices -- <folder with NAME.raw> <out.bin>
//! or back again, to listen: voices --out <voice> <folder>
//! Each NAME.raw is one line of `copilot::LINES`: 16-bit samples, one channel, 48 kHz.
use sc_edge::copilot::{LINES, RATE};
use unsafe_libopus as opus;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == "--out" {
        for (say, name, _) in LINES {
            let raw: Vec<u8> = sc_edge::copilot::sound(&args[1], say, 1.0).into_iter().flat_map(i16::to_le_bytes).collect();
            std::fs::write(format!("{}/{name}.raw", args[2]), raw).unwrap();
        }
        return;
    }
    let frame = RATE / 50;
    let mut file = Vec::new();
    for (_, name, _) in LINES {
        let raw = std::fs::read(format!("{}/{name}.raw", args[0])).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut pcm: Vec<i16> = raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        pcm.resize(pcm.len().div_ceil(frame) * frame, 0);
        let mut error = 0;
        let at = unsafe { opus::opus_encoder_create(RATE as i32, 1, opus::OPUS_APPLICATION_VOIP, &mut error) };
        assert_eq!(error, opus::OPUS_OK);
        unsafe { opus::opus_encoder_ctl!(at, opus::OPUS_SET_BITRATE_REQUEST, 28_000) };
        file.extend(((pcm.len() / frame) as u16).to_le_bytes());
        for piece in pcm.chunks_exact(frame) {
            let mut out = [0u8; 1500];
            let n = unsafe { opus::opus_encode(at, piece.as_ptr(), frame as i32, out.as_mut_ptr(), out.len() as i32) };
            assert!(n > 0, "{name}: {n}");
            file.extend((n as u16).to_le_bytes());
            file.extend(&out[..n as usize]);
        }
        unsafe { opus::opus_encoder_destroy(at) };
    }
    std::fs::write(&args[1], &file).unwrap();
    println!("{}: {} bytes", args[1], file.len());
}
