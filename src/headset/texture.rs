//! The HUD's picture as SteamVR likes it: a texture on the graphics card its headset hangs on.
//! Handed over as plain bytes, a picture goes blank for a moment each time a new one comes, which flickers. Two textures
//! take turns, so that the one SteamVR shows is never the one written to.

use crate::draw::Picture;
use std::ffi::c_void;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory1};

pub struct Textures {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    pair: [Option<ID3D11Texture2D>; 2],
    size: (usize, usize),
    next: usize,
}

impl Textures {
    /// `adapter`: the number of the graphics card the headset hangs on, where SteamVR says.
    pub fn new(adapter: Option<u32>) -> Result<Self> {
        // SAFETY: plain calls in the order Direct3D asks for; everything made is owned and let go by itself.
        unsafe {
            let card: Option<IDXGIAdapter> = match adapter {
                Some(n) => CreateDXGIFactory1::<IDXGIFactory1>().and_then(|f| f.EnumAdapters(n)).ok(),
                None => None,
            };
            let kind = if card.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_HARDWARE };
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(card.as_ref(), kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let none = || windows::core::Error::from(windows::Win32::Foundation::E_FAIL);
            Ok(Textures { device: device.ok_or_else(none)?, context: context.ok_or_else(none)?, pair: [None, None], size: (0, 0), next: 0 })
        }
    }

    /// Writes the picture into the texture that is not on show. The pointer holds until the next two pictures are in.
    pub fn take(&mut self, p: &Picture) -> Result<*mut c_void> {
        if self.size != (p.w, p.h) {
            (self.pair, self.size) = ([None, None], (p.w, p.h));
        }
        self.next ^= 1;
        let slot = &mut self.pair[self.next];
        // SAFETY: the picture has w * h points of four bytes, which is what the call is told.
        unsafe {
            if slot.is_none() {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: p.w as u32,
                    Height: p.h as u32,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                };
                self.device.CreateTexture2D(&desc, None, Some(slot))?;
            }
            let texture = slot.as_ref().ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
            assert!(p.rgba.len() >= p.w * p.h * 4);
            self.context.UpdateSubresource(texture, 0, None, p.rgba.as_ptr().cast(), p.w as u32 * 4, 0);
            self.context.Flush();
            Ok(texture.as_raw())
        }
    }
}
