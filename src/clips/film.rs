//! The clip recorder's work on Windows: the screen through Direct3D's own copy of the desktop, or what is seen in the
//! headset through SteamVR; the sound the PC plays, and Windows' own video writer, which uses the graphics card's encoder.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::core::{Interface, Result, GUID, HSTRING};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, HMONITOR, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

use super::view::{crop, Beat};
use super::Set;
use crate::headset::mirror::{self, Mirror};

/// Media Foundation counts in tenths of a microsecond.
const SECOND: f64 = 1e7;
const RATE: u32 = 48_000;
/// Pictures on their way through the encoder at most; with none free one is left out.
const SLOTS: usize = 16;

fn long(a: u32, b: u32) -> u64 {
    u64::from(a) << 32 | u64::from(b)
}

fn other(words: &str) -> windows::core::Error {
    windows::core::Error::new(windows::Win32::Foundation::E_FAIL, words)
}

/// Ready for this thread. Media Foundation stays up until the app ends.
pub fn begin() -> Result<()> {
    // SAFETY: asked once per thread, as both want it.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL)
    }
}

/// A picture that is written into again once the encoder has let go of it.
struct Slot {
    texture: ID3D11Texture2D,
    view: ID3D11VideoProcessorOutputView,
    buffer: IMFMediaBuffer,
    sample: IMFSample,
    /// How many owned each of the three when nobody else did.
    own: [u32; 3],
}

/// How many own this now.
fn owners(x: &impl Interface) -> u32 {
    let raw = x.as_raw();
    // SAFETY: every COM object begins with these three calls; one more owner for a moment changes nothing.
    unsafe {
        let calls = &**raw.cast::<*const windows::core::IUnknown_Vtbl>();
        (calls.AddRef)(raw);
        (calls.Release)(raw)
    }
}

thread_local! {
    static AT: std::cell::Cell<&'static str> = const { std::cell::Cell::new("starting") };
}

/// What was being done last, for the log: Windows' own words for a failure seldom say.
pub fn at() -> &'static str {
    AT.get()
}

impl Slot {
    fn count(&self) -> [u32; 3] {
        [owners(&self.texture), owners(&self.buffer), owners(&self.sample)]
    }
}

/// Where the pictures come from.
enum Source {
    /// The screen the game is on, and when it was last asked for in vain.
    Screen { output: IDXGIOutput1, copy: Option<IDXGIOutputDuplication>, lost: Instant },
    /// One eye's picture in the headset, and the part of it that is filmed.
    Headset { mirror: Mirror, part: D3D11_BOX },
}

/// The screen the game is on, or the headset.
pub struct Eyes {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    video: ID3D11VideoContext,
    manager: IMFDXGIDeviceManager,
    source: Source,
    /// The newest picture, and its shape.
    last: ID3D11Texture2D,
    from: (u32, u32),
    processor: ID3D11VideoProcessor,
    view: ID3D11VideoProcessorInputView,
    slots: Vec<Slot>,
    pub to: (u32, u32),
    pub seen: bool,
}

/// As large as asked for or as the screen, whichever is less, and even both ways, as the encoder wants.
pub fn shape((w, h): (u32, u32), high: u32) -> (u32, u32) {
    let nh = if high == 0 { h } else { h.min(high) };
    let nw = (u64::from(w) * u64::from(nh) / u64::from(h.max(1))) as u32;
    // H.264 goes up to 4096 across.
    let (nw, nh) = if nw > 4096 { (4096, (u64::from(nh) * 4096 / u64::from(nw)) as u32) } else { (nw, nh) };
    (nw & !1, nh & !1)
}

/// A kind of picture the graphics card's video part takes, with the same bytes as this one.
fn plain(kind: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match kind {
        DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => Some(DXGI_FORMAT_R8G8B8A8_UNORM),
        DXGI_FORMAT_B8G8R8A8_TYPELESS | DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => Some(DXGI_FORMAT_B8G8R8A8_UNORM),
        DXGI_FORMAT_R10G10B10A2_TYPELESS | DXGI_FORMAT_R10G10B10A2_UNORM => Some(DXGI_FORMAT_R10G10B10A2_UNORM),
        _ => None,
    }
}

/// Asks Windows to let this app's work through while a game keeps the graphics card busy: a picture is copied in a
/// moment, but without this it waits for the game's turn to end each time. Gives back what was granted.
pub fn hurry(on: bool) -> &'static str {
    use windows_sys::Win32::System::{LibraryLoader::{GetModuleHandleW, GetProcAddress}, Threading::GetCurrentProcess};
    const NORMAL: i32 = 2;
    let gdi: Vec<u16> = "gdi32.dll\0".encode_utf16().collect();
    // SAFETY: gdi32 is there in every program with a window, and stays; the call is declared as in d3dkmthk.h.
    unsafe {
        let Some(f) = GetProcAddress(GetModuleHandleW(gdi.as_ptr()), c"D3DKMTSetProcessSchedulingPriorityClass".as_ptr().cast()) else { return "ordinary" };
        let set: unsafe extern "system" fn(*mut std::ffi::c_void, i32) -> i32 = std::mem::transmute(f);
        let wishes: &[(i32, &str)] = if on { &[(4, "high"), (3, "raised")] } else { &[(NORMAL, "ordinary")] };
        wishes.iter().find(|w| set(GetCurrentProcess(), w.0) == 0).map_or("ordinary", |w| w.1)
    }
}

/// Direct3D on this graphics card, for the video part and the encoder's threads.
unsafe fn device(adapter: &IDXGIAdapter) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut device, mut context) = (None, None);
    D3D11CreateDevice(adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
    let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.ok_or_else(|| other("no Direct3D device"))?, context.ok_or_else(|| other("no Direct3D context"))?);
    // The encoder works on threads of its own.
    let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    // Of the work in this app, too, the clip's goes first.
    let _ = device.cast::<IDXGIDevice>()?.SetGPUThreadPriority(7);
    Ok((device, context))
}

impl Eyes {
    /// The headset if it is asked for and there; if not, it says why, and takes the screen the window `window` is on.
    pub fn open(window: isize, set: &Set, say: impl Fn(String)) -> Result<Self> {
        if set.view.is_some() {
            match Self::headset(set) {
                Ok(eyes) => return Ok(eyes),
                Err(e) => say(format!("the screen is filmed, as the headset's picture could not be had ({}: {e}).", at())),
            }
        }
        Self::screen(window, set)
    }

    fn headset(set: &Set) -> std::result::Result<Self, String> {
        let view = set.view.ok_or("not asked for")?;
        let told = |e: windows::core::Error| e.to_string();
        // SAFETY: plain calls in the order Direct3D asks for; everything made is owned and let go by itself.
        unsafe {
            AT.set("asking SteamVR for the headset's picture");
            let all: IDXGIFactory1 = CreateDXGIFactory1().map_err(told)?;
            let (device, context) = all.EnumAdapters(mirror::card().unwrap_or(0)).and_then(|a| device(&a)).map_err(told)?;
            let mirror = Mirror::open(&device, view.eye)?;
            let mut has = D3D11_TEXTURE2D_DESC::default();
            mirror.texture.GetDesc(&mut has);
            let kind = plain(has.Format).filter(|_| has.SampleDesc.Count == 1).ok_or_else(|| format!("a kind of picture this recorder does not know ({}, {})", has.Format.0, has.SampleDesc.Count))?;
            let [x, y, w, h] = crop(&mirror.eye, (has.Width, has.Height), [mirror.aim[0], mirror.aim[1] + view.up], view.much);
            let part = D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 };
            Self::with(device, context, Source::Headset { mirror, part }, (w, h), kind, set).map_err(told)
        }
    }

    fn screen(window: isize, set: &Set) -> Result<Self> {
        // SAFETY: as above.
        unsafe {
            AT.set("finding the game's screen");
            let monitor = MonitorFromWindow(HWND(window as *mut _), MONITOR_DEFAULTTOPRIMARY);
            let (adapter, output) = screen(monitor)?;
            AT.set("starting the graphics card's video part");
            let (device, context) = device(&adapter)?;
            AT.set("asking for the screen's picture");
            let copy = output.DuplicateOutput(&device)?;
            let mode = copy.GetDesc().ModeDesc;
            Self::with(device, context, Source::Screen { output, copy: Some(copy), lost: Instant::now() }, (mode.Width, mode.Height), DXGI_FORMAT_B8G8R8A8_UNORM, set)
        }
    }

    /// `from`: how large its pictures are, `kind`: of what kind.
    unsafe fn with(device: ID3D11Device, context: ID3D11DeviceContext, source: Source, from: (u32, u32), kind: DXGI_FORMAT, set: &Set) -> Result<Self> {
        let (mut token, mut manager) = (0, None);
        MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
        let manager = manager.ok_or_else(|| other("no device manager"))?;
        manager.ResetDevice(&device, token)?;
        let to = shape(from, set.high);
        AT.set("preparing the pictures");
        let last = texture(&device, from, kind, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE)?;

        // The graphics card's own video part makes the picture smaller and turns its colours into video's.
        let maker: ID3D11VideoDevice = device.cast()?;
        let rate = DXGI_RATIONAL { Numerator: set.fps, Denominator: 1 };
        let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: rate, InputWidth: from.0, InputHeight: from.1, OutputFrameRate: rate, OutputWidth: to.0, OutputHeight: to.1, Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL };
        let kinds = maker.CreateVideoProcessorEnumerator(&content)?;
        let processor = maker.CreateVideoProcessor(&kinds, 0)?;
        let video: ID3D11VideoContext = context.cast()?;
        if let Ok(v) = video.cast::<ID3D11VideoContext1>() {
            v.VideoProcessorSetStreamColorSpace1(&processor, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
            v.VideoProcessorSetOutputColorSpace1(&processor, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
        }
        video.VideoProcessorSetStreamFrameFormat(&processor, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
        // No sharpening or smoothing of the driver's own.
        video.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
        let mut view = None;
        let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 } } };
        maker.CreateVideoProcessorInputView(&last, &kinds, &desc, Some(&mut view))?;
        let view = view.ok_or_else(|| other("no view of the picture"))?;
        let mut slots = Vec::new();
        for _ in 0..SLOTS {
            slots.push(slot(&device, &maker, &kinds, to)?);
        }
        Ok(Eyes { device, context, video, manager, source, last, from, processor, view, slots, to, seen: false })
    }

    /// What is filmed, for the log.
    pub fn what(&self) -> String {
        let (w, h) = self.from;
        match &self.source {
            Source::Screen { .. } => format!("the screen, {w}x{h}"),
            Source::Headset { mirror, .. } => format!("the headset's {} eye, {w}x{h} of its picture", if mirror.eye.reach[1] > -mirror.eye.reach[0] { "right" } else { "left" }),
        }
    }

    /// The headset was filmed, and SteamVR has closed.
    pub fn gone(&self) -> bool {
        matches!(&self.source, Source::Headset { mirror, .. } if !mirror.alive())
    }

    /// Takes the newest picture, waiting this long at most for a change of the screen. True when there is a new one.
    pub fn look(&mut self, wait: Duration) -> Result<bool> {
        let (output, copy, lost) = match &mut self.source {
            Source::Headset { mirror, part } => {
                if !mirror.alive() {
                    return Err(other("SteamVR closed, and the headset's picture with it"));
                }
                // SAFETY: the part lies within the texture, and both are of one kind.
                unsafe { self.context.CopySubresourceRegion(&self.last, 0, 0, 0, 0, &mirror.texture, 0, Some(part)) };
                self.seen = true;
                return Ok(true);
            }
            Source::Screen { output, copy, lost } => (output, copy, lost),
        };
        // SAFETY: the picture is copied before it is handed back.
        unsafe {
            let Some(now) = copy else {
                std::thread::sleep(wait);
                // Taken away for a moment, as when another program goes full screen or Windows asks for a yes.
                if lost.elapsed() > Duration::from_millis(300) {
                    *lost = Instant::now();
                    if let Ok(new) = output.DuplicateOutput(&self.device) {
                        let mode = new.GetDesc().ModeDesc;
                        if (mode.Width, mode.Height) != self.from {
                            return Err(other("the screen changed its size"));
                        }
                        *copy = Some(new);
                    }
                }
                return Ok(false);
            };
            let (mut info, mut got) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match now.AcquireNextFrame(wait.as_millis() as u32, &mut info, &mut got) {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => {
                    (*copy, *lost) = (None, Instant::now());
                    return Ok(false);
                }
                Err(e) => return Err(e),
            }
            // Zero when only the mouse moved.
            let new = info.LastPresentTime != 0 || !self.seen;
            let done = match got.filter(|_| new) {
                Some(got) => got.cast::<ID3D11Texture2D>().map(|t| self.context.CopyResource(&self.last, &t)),
                None => Ok(()),
            };
            now.ReleaseFrame()?;
            done?;
            self.seen |= new;
            Ok(new)
        }
    }

    /// The newest picture as the encoder takes it. `None` when all are still in use.
    fn picture(&mut self) -> Result<Option<&IMFSample>> {
        let Some(slot) = self.slots.iter().find(|s| s.count() == s.own) else { return Ok(None) };
        let mut stream = D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: std::mem::ManuallyDrop::new(Some(self.view.clone())), ..Default::default() };
        // SAFETY: one stream with one picture; the view counted up for it is let go right after.
        unsafe {
            let done = self.video.VideoProcessorBlt(&self.processor, &slot.view, 0, std::slice::from_ref(&stream));
            std::mem::ManuallyDrop::drop(&mut stream.pInputSurface);
            done?;
        }
        Ok(Some(&slot.sample))
    }
}

/// The graphics card and the output that show this monitor, or the first there is.
unsafe fn screen(monitor: HMONITOR) -> Result<(IDXGIAdapter, IDXGIOutput1)> {
    let all: IDXGIFactory1 = CreateDXGIFactory1()?;
    let mut first = None;
    for a in 0.. {
        let Ok(adapter) = all.EnumAdapters(a) else { break };
        for o in 0.. {
            let Ok(output) = adapter.EnumOutputs(o) else { break };
            let ours = output.GetDesc()?.Monitor == monitor;
            let found = (adapter.clone(), output.cast()?);
            if ours {
                return Ok(found);
            }
            first.get_or_insert(found);
        }
    }
    first.ok_or_else(|| other("no screen found"))
}

unsafe fn texture(device: &ID3D11Device, (w, h): (u32, u32), format: DXGI_FORMAT, bind: D3D11_BIND_FLAG) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: bind.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
    let mut t = None;
    device.CreateTexture2D(&desc, None, Some(&mut t))?;
    t.ok_or_else(|| other("no picture"))
}

unsafe fn slot(device: &ID3D11Device, maker: &ID3D11VideoDevice, kinds: &ID3D11VideoProcessorEnumerator, to: (u32, u32)) -> Result<Slot> {
    // Meant for the encoder too, where the driver knows that.
    let texture = texture(device, to, DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET | D3D11_BIND_VIDEO_ENCODER).or_else(|_| texture(device, to, DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET))?;
    let desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } } };
    let mut view = None;
    maker.CreateVideoProcessorOutputView(&texture, kinds, &desc, Some(&mut view))?;
    let buffer = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, &texture, 0, false)?;
    buffer.SetCurrentLength(buffer.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
    let sample = MFCreateSample()?;
    sample.AddBuffer(&buffer)?;
    let mut s = Slot { texture, view: view.ok_or_else(|| other("no view to write into"))?, buffer, sample, own: [0; 3] };
    s.own = s.count();
    Ok(s)
}

/// What the PC plays, as stereo at 48 kHz.
pub struct Ears {
    client: IAudioClient,
    capture: IAudioCaptureClient,
}

impl Ears {
    pub fn open() -> Result<Self> {
        // SAFETY: the usual order of calls; the format is a plain struct that outlives its use.
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = all.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            // Windows turns whatever the device plays into that format; a quarter of a second fits in between.
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_500_000, 0, &format, None)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Ears { client, capture })
        }
    }

    /// What came since last asked.
    pub fn listen(&self, to: &mut Vec<u8>) -> Result<()> {
        // SAFETY: each packet is read as long as told and then handed back.
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
                let bytes = n as usize * 4;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    to.resize(to.len() + bytes, 0);
                } else {
                    to.extend_from_slice(std::slice::from_raw_parts(data, bytes));
                }
                self.capture.ReleaseBuffer(n)?;
            }
        }
        Ok(())
    }
}

impl Drop for Ears {
    fn drop(&mut self) {
        // SAFETY: a started client is stopped once.
        let _ = unsafe { self.client.Stop() };
    }
}

/// One video file being written.
pub struct Film {
    writer: IMFSinkWriter,
    video: u32,
    sound: Option<u32>,
    pub path: PathBuf,
    pub began: Instant,
    /// When the last picture was written, in seconds, how many were, and when the next is due.
    last: f64,
    beat: Beat,
    pub pictures: u32,
    pub missed: u32,
    /// Moments of sound written so far.
    heard: u64,
}

// SAFETY: Media Foundation's objects may be used from any thread of this kind, and only one uses it at a time.
unsafe impl Send for Film {}

impl Film {
    pub fn open(path: &Path, eyes: &Eyes, set: &Set, sound: bool) -> Result<Self> {
        // SAFETY: attributes and types are made, filled in and handed over in the documented order.
        unsafe {
            AT.set("starting the video encoder");
            let mut wishes = None;
            MFCreateAttributes(&mut wishes, 4)?;
            let wishes = wishes.ok_or_else(|| other("no attributes"))?;
            wishes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            // It never holds this thread up: how many pictures wait is bounded by the slots.
            wishes.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            wishes.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &eyes.manager)?;
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &wishes)?;

            let kind = |sub: &GUID| -> Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, long(eyes.to.0, eyes.to.1))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, long(set.fps, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, long(1, 1))?;
                t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
                t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(t)
            };
            let out = kind(&MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, super::bits(eyes.to.1, set.fps))?;
            out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            let video = writer.AddStream(&out)?;
            let into = kind(&MFVideoFormat_NV12)?;
            into.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
            // A whole picture every second, for cutting and jumping about; and no picture that waits for a later one.
            let mut how = None;
            MFCreateAttributes(&mut how, 2)?;
            if let Some(how) = &how {
                how.SetUINT32(&CODECAPI_AVEncMPVGOPSize, set.fps)?;
                how.SetUINT32(&CODECAPI_AVEncMPVDefaultBPictureCount, 0)?;
            }
            if writer.SetInputMediaType(video, &into, how.as_ref()).is_err() {
                writer.SetInputMediaType(video, &into, None)?;
            }

            AT.set("starting the sound encoder");
            let sound = if sound {
                let kind = |sub: &GUID, bytes: u32| -> Result<IMFMediaType> {
                    let t = MFCreateMediaType()?;
                    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                    t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                    t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
                    t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                    t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes)?;
                    Ok(t)
                };
                let sound = writer.AddStream(&kind(&MFAudioFormat_AAC, 24_000)?)?;
                let into = kind(&MFAudioFormat_PCM, RATE * 4)?;
                into.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                into.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
                writer.SetInputMediaType(sound, &into, None)?;
                Some(sound)
            } else {
                None
            };
            AT.set("beginning the file");
            writer.BeginWriting()?;
            AT.set("filming");
            Ok(Film { writer, video, sound, path: path.to_owned(), began: Instant::now(), last: f64::MIN, beat: Beat::default(), pictures: 0, missed: 0, heard: 0 })
        }
    }

    pub fn long(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    /// How long until the next picture is due, in seconds, at so many a second.
    pub fn left(&self, rate: f64) -> f64 {
        self.beat.left(self.long(), rate)
    }

    /// Writes the newest picture, now that one is due. Without a new one it does so only now and then.
    pub fn picture(&mut self, eyes: &mut Eyes, new: bool, rate: f64) -> Result<()> {
        let now = self.long();
        if !eyes.seen || (!new && now - self.last < 0.5) {
            return Ok(());
        }
        self.beat.done(now, rate);
        // SAFETY: the sample is ours; the writer keeps it until it is encoded, and only then is it used again.
        unsafe {
            match eyes.picture()? {
                None => self.missed += 1,
                Some(s) => {
                    s.SetSampleTime((now * SECOND) as i64)?;
                    s.SetSampleDuration((SECOND / rate) as i64)?;
                    self.writer.WriteSample(self.video, s)?;
                    (self.last, self.pictures) = (now, self.pictures + 1);
                }
            }
        }
        Ok(())
    }

    /// Writes what was heard. Where the PC was silent nothing comes at all, so that is filled up.
    pub fn sound(&mut self, new: &mut Vec<u8>) -> Result<()> {
        let Some(stream) = self.sound else {
            new.clear();
            return Ok(());
        };
        let due = (self.long() * f64::from(RATE)) as u64;
        let came = (new.len() / 4) as u64;
        let gap = super::silence(self.heard, came, due);
        if gap > 0 {
            new.splice(0..0, std::iter::repeat_n(0, gap as usize * 4));
        }
        if new.is_empty() {
            return Ok(());
        }
        // SAFETY: the buffer is as long as asked for and written before its length is told.
        unsafe {
            let buffer = MFCreateMemoryBuffer(new.len() as u32)?;
            let mut to = std::ptr::null_mut();
            buffer.Lock(&mut to, None, None)?;
            std::ptr::copy_nonoverlapping(new.as_ptr(), to, new.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(new.len() as u32)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&buffer)?;
            let n = (new.len() / 4) as u64;
            s.SetSampleTime((self.heard as f64 / f64::from(RATE) * SECOND) as i64)?;
            s.SetSampleDuration((n as f64 / f64::from(RATE) * SECOND) as i64)?;
            self.writer.WriteSample(stream, &s)?;
            self.heard += n;
        }
        new.clear();
        Ok(())
    }

    /// Ends the file. Until then no player can read it.
    pub fn close(self) -> Result<PathBuf> {
        // SAFETY: once, as the last call.
        unsafe { self.writer.Finalize()? };
        Ok(self.path)
    }
}

/// Puts files of the same making one after the other, without encoding anything again.
pub fn join(parts: &[PathBuf], to: &Path) -> Result<()> {
    const ANY: u32 = MF_SOURCE_READER_ANY_STREAM.0 as u32;
    // SAFETY: readers and writer are used in the documented order, one at a time.
    unsafe {
        let mut film = None::<(IMFSinkWriter, Vec<u32>)>;
        let mut before = 0i64;
        for part in parts {
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(part.as_os_str()), None)?;
            let kinds: Vec<IMFMediaType> = (0..4).map_while(|i| reader.GetNativeMediaType(i, 0).ok()).collect();
            if kinds.is_empty() {
                return Err(other("a part is empty"));
            }
            if film.is_none() {
                let writer = MFCreateSinkWriterFromURL(&HSTRING::from(to.as_os_str()), None, None)?;
                let mut streams = Vec::new();
                for kind in &kinds {
                    let s = writer.AddStream(kind)?;
                    writer.SetInputMediaType(s, kind, None)?;
                    streams.push(s);
                }
                writer.BeginWriting()?;
                film = Some((writer, streams));
            }
            let (writer, streams) = film.as_ref().expect("made above");
            reader.SetStreamSelection(ANY_OF_ALL, true)?;
            let (mut end, mut ended) = (0i64, 0);
            while ended < kinds.len() {
                let (mut stream, mut flags, mut at, mut sample) = (0, 0, 0, None);
                reader.ReadSample(ANY, 0, Some(&mut stream), Some(&mut flags), Some(&mut at), Some(&mut sample))?;
                if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                    return Err(other("a part could not be read"));
                }
                ended += usize::from(flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0);
                let (Some(s), Some(&into)) = (sample, streams.get(stream as usize)) else { continue };
                s.SetSampleTime(at + before)?;
                if let Ok(order) = s.GetUINT64(&MFSampleExtension_DecodeTimestamp) {
                    s.SetUINT64(&MFSampleExtension_DecodeTimestamp, order.wrapping_add(before as u64))?;
                }
                end = end.max(at + s.GetSampleDuration().unwrap_or(0));
                writer.WriteSample(into, &s)?;
            }
            before += end;
        }
        film.ok_or_else(|| other("nothing to put together"))?.0.Finalize()
    }
}

const ANY_OF_ALL: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;

/// Reads a finished clip back: how long it is, how many pictures and whether it has sound.
pub fn check(path: &Path) -> Result<(f64, u32, bool)> {
    // SAFETY: as in `join`.
    unsafe {
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None)?;
        let streams = (0..4).map_while(|i| reader.GetNativeMediaType(i, 0).ok()).map(|t| t.GetMajorType().unwrap_or_default()).collect::<Vec<_>>();
        reader.SetStreamSelection(ANY_OF_ALL, true)?;
        let (mut end, mut pictures, mut ended) = (0i64, 0, 0);
        while ended < streams.len() {
            let (mut stream, mut flags, mut at, mut sample) = (0, 0, 0, None);
            reader.ReadSample(MF_SOURCE_READER_ANY_STREAM.0 as u32, 0, Some(&mut stream), Some(&mut flags), Some(&mut at), Some(&mut sample))?;
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err(other("it could not be read back"));
            }
            ended += usize::from(flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0);
            if let Some(s) = sample {
                end = end.max(at + s.GetSampleDuration().unwrap_or(0));
                pictures += u32::from(streams.get(stream as usize) == Some(&MFMediaType_Video));
            }
        }
        Ok((end as f64 / SECOND, pictures, streams.contains(&MFMediaType_Audio)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_is_asked_for_an_earlier_turn_and_back() {
        // Whatever it grants, it is a word for the log, and nothing falls over.
        assert!(["high", "raised", "ordinary"].contains(&hurry(true)));
        assert_eq!(hurry(false), "ordinary");
    }
}
