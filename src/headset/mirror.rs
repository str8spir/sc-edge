//! What you see in the headset, as SteamVR has put it together: the game with everything that lies over it, this app's
//! visor among it. For the clips. SteamVR gives it as a texture for each eye that stays up to date by itself.

use super::gaze::Eye;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11ShaderResourceView, ID3D11Texture2D};

// Places in IVRCompositor_029's table of functions, as openvr_capi.h lists them.
const MIRROR: usize = 35;
const RELEASE: usize = 36;

/// The stay in SteamVR that the overlay has open. Its functions may be called only while it lasts, so both sides hold
/// the lock as they do.
struct Link {
    /// Counts the stays.
    of: u64,
    table: usize,
    card: Option<u32>,
    eyes: [Eye; 2],
    /// The middle of the visor, in degrees to the right and up.
    aim: [f32; 2],
    held: Vec<usize>,
}

static LINK: Mutex<Option<Link>> = Mutex::new(None);
/// The same as whether there is a link, for those who must not wait for the lock.
static THERE: AtomicBool = AtomicBool::new(false);
static STAYS: AtomicU64 = AtomicU64::new(1);

fn link() -> MutexGuard<'static, Option<Link>> {
    LINK.lock().unwrap_or_else(|e| e.into_inner())
}

/// SteamVR is there. `table`: its compositor's functions.
pub fn open(table: *const usize, card: Option<u32>) {
    let of = STAYS.fetch_add(1, Ordering::Relaxed);
    let mut l = link();
    *l = (!table.is_null()).then(|| Link { of, table: table as usize, card, eyes: [Eye::default(); 2], aim: [0.0; 2], held: Vec::new() });
    THERE.store(l.is_some(), Ordering::Relaxed);
}

/// How the eyes see now, and where the visor is.
pub fn told(eyes: Option<[Eye; 2]>, aim: [f32; 2]) {
    if let Some(l) = link().as_mut() {
        l.aim = aim;
        l.eyes = eyes.unwrap_or(l.eyes);
    }
}

/// Before SteamVR is left: gives back what the clips still have of it.
pub fn close() {
    let mut link = link();
    THERE.store(false, Ordering::Relaxed);
    if let Some(l) = link.take() {
        for v in l.held {
            // SAFETY: SteamVR is still there, and gave this out itself.
            unsafe { give_back(l.table, v) };
        }
    }
}

unsafe fn give_back(table: usize, view: usize) {
    let f = std::mem::transmute::<usize, unsafe extern "system" fn(*mut c_void)>(*(table as *const usize).add(RELEASE));
    f(view as *mut c_void);
}

/// Whether there is a picture to be had.
pub fn there() -> bool {
    THERE.load(Ordering::Relaxed)
}

/// The number of the graphics card the headset hangs on.
pub fn card() -> Option<u32> {
    link().as_ref().and_then(|l| l.card)
}

/// One eye's picture.
pub struct Mirror {
    of: u64,
    view: usize,
    pub texture: ID3D11Texture2D,
    pub eye: Eye,
    pub aim: [f32; 2],
}

impl Mirror {
    pub fn open(device: &ID3D11Device, eye: usize) -> Result<Mirror, String> {
        let mut l = link();
        let l = l.as_mut().ok_or("SteamVR is not there")?;
        let mut view = std::ptr::null_mut();
        // SAFETY: the lock is held, so SteamVR is there. It hands out a view of a texture on this device, which is read
        // without taking it over.
        unsafe {
            let f = std::mem::transmute::<usize, unsafe extern "system" fn(i32, *mut c_void, *mut *mut c_void) -> i32>(*(l.table as *const usize).add(MIRROR));
            let e = f(eye as i32, device.as_raw(), &mut view);
            if e != 0 || view.is_null() {
                return Err(format!("SteamVR gives no picture of the headset (error {e})"));
            }
            l.held.push(view as usize);
            let texture = ID3D11ShaderResourceView::from_raw_borrowed(&view).map(|v| v.GetResource().and_then(|r| r.cast::<ID3D11Texture2D>()));
            match texture {
                Some(Ok(texture)) => Ok(Mirror { of: l.of, view: view as usize, texture, eye: l.eyes[eye.min(1)], aim: l.aim }),
                wrong => {
                    l.held.pop();
                    give_back(l.table, view as usize);
                    Err(format!("SteamVR's picture is no texture ({:?})", wrong.and_then(|w| w.err()).map(|e| e.code())))
                }
            }
        }
    }

    /// Whether SteamVR still keeps it up to date.
    pub fn alive(&self) -> bool {
        link().as_ref().is_some_and(|l| l.of == self.of)
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        if let Some(l) = link().as_mut().filter(|l| l.of == self.of) {
            if let Some(n) = l.held.iter().position(|v| *v == self.view) {
                l.held.swap_remove(n);
                // SAFETY: as in `close`.
                unsafe { give_back(l.table, self.view) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_SAMPLE_DESC};

    static OUT: AtomicUsize = AtomicUsize::new(0);

    /// As SteamVR does it: a view of a texture on the caller's device. Its red says how far right, its green how far
    /// down.
    unsafe extern "system" fn mirror(eye: i32, device: *mut c_void, view: *mut *mut c_void) -> i32 {
        let device = ID3D11Device::from_raw_borrowed(&device).unwrap();
        let bytes: Vec<u8> = (0..256 * 256).flat_map(|n| [(n % 256) as u8, (n / 256) as u8, eye as u8, 255]).collect();
        let desc = D3D11_TEXTURE2D_DESC { Width: 256, Height: 256, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, CPUAccessFlags: 0, MiscFlags: 0 };
        let mut t = None;
        device.CreateTexture2D(&desc, Some(&D3D11_SUBRESOURCE_DATA { pSysMem: bytes.as_ptr().cast(), SysMemPitch: 1024, SysMemSlicePitch: 0 }), Some(&mut t)).unwrap();
        let mut v = None;
        device.CreateShaderResourceView(&t.unwrap(), None, Some(&mut v)).unwrap();
        *view = v.unwrap().into_raw();
        OUT.fetch_add(1, Ordering::SeqCst);
        0
    }

    unsafe extern "system" fn release(view: *mut c_void) {
        drop(ID3D11ShaderResourceView::from_raw(view));
        OUT.fetch_sub(1, Ordering::SeqCst);
    }

    #[test]
    fn the_picture_comes_and_everything_is_given_back() {
        let mut table = [0usize; 40];
        (table[MIRROR], table[RELEASE]) = (mirror as *const () as usize, release as *const () as usize);
        // SAFETY: a device of our own, and the calls as Direct3D documents them.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).unwrap();
            let (device, context) = (device.unwrap(), context.unwrap());
            assert!(Mirror::open(&device, 1).is_err(), "no SteamVR yet");
            open(table.as_ptr(), Some(0));
            told(None, [0.0, -13.0]);
            assert!(there() && card() == Some(0));
            let m = Mirror::open(&device, 1).unwrap();
            assert!(m.alive() && m.aim == [0.0, -13.0] && OUT.load(Ordering::SeqCst) == 1);
            // A part of it, copied into a texture of the plain kind as the recorder does, and read.
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            m.texture.GetDesc(&mut desc);
            (desc.Width, desc.Height, desc.Format) = (64, 36, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM);
            (desc.Usage, desc.BindFlags, desc.CPUAccessFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32);
            let mut to = None;
            device.CreateTexture2D(&desc, None, Some(&mut to)).unwrap();
            let to = to.unwrap();
            context.CopySubresourceRegion(&to, 0, 0, 0, 0, &m.texture, 0, Some(&D3D11_BOX { left: 100, top: 40, front: 0, right: 164, bottom: 76, back: 1 }));
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&to, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
            let row = std::slice::from_raw_parts(map.pData.cast::<u8>().add(map.RowPitch as usize * 35), 256);
            assert_eq!((&row[..4], &row[252..]), (&[100, 75, 1, 255][..], &[163, 75, 1, 255][..]));
            context.Unmap(&to, 0);
            drop(m);
            assert_eq!(OUT.load(Ordering::SeqCst), 0, "given back when the recording ends");
            // SteamVR closes in the middle of one.
            let m = Mirror::open(&device, 0).unwrap();
            close();
            assert!(!m.alive() && !there() && OUT.load(Ordering::SeqCst) == 0);
            open(table.as_ptr(), None);
            assert!(!m.alive(), "another stay is not the same");
            drop(m);
            close();
            assert_eq!(OUT.load(Ordering::SeqCst), 0, "and not twice");
        }
    }
}
