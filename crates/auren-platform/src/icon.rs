//! Site icons and wallpapers: from a picture to pixels, with Windows' own decoder.

use std::path::Path;

use auren_ui::Icon;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IStream,
};
use windows::core::{HSTRING, Result};

/// Icons are drawn at 16 points, so this is enough for a display at 300%.
const ICON: u32 = 48;
/// Longest side of a wallpaper. It is held in memory, at four bytes a pixel.
const PICTURE: u32 = 1920;

pub fn decode(stream: &IStream) -> Result<Icon> {
    // SAFETY: COM is initialised on this thread, and the stream outlives the calls it is passed to.
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromStream(stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        first_frame(&factory, &decoder, ICON)
    }
}

/// Reads a picture file. For a thread that does nothing else.
pub fn read(path: &Path) -> Result<Icon> {
    // SAFETY: COM is initialised here and let go of after everything made with it.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let picture = (|| {
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let path = HSTRING::from(path.as_os_str());
            let decoder =
                factory.CreateDecoderFromFilename(&path, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            first_frame(&factory, &decoder, PICTURE)
        })();
        CoUninitialize();
        picture
    }
}

fn first_frame(factory: &IWICImagingFactory, decoder: &IWICBitmapDecoder, largest: u32) -> Result<Icon> {
    // SAFETY: every out-pointer and buffer is a local that outlives the call it is passed to.
    unsafe {
        let frame = decoder.GetFrame(0)?;
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height)?;
        let longest = width.max(height).max(1);
        if longest > largest {
            let scale = |side: u32| ((u64::from(side) * u64::from(largest) / u64::from(longest)) as u32).max(1);
            (width, height) = (scale(width), scale(height));
        }
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&frame, width, height, WICBitmapInterpolationModeFant)?;
        let converter = factory.CreateFormatConverter()?;
        let none = WICBitmapDitherTypeNone;
        converter.Initialize(&scaler, &GUID_WICPixelFormat32bppRGBA, none, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut rgba = vec![0; (width * height * 4) as usize];
        converter.CopyPixels(std::ptr::null(), width * 4, &mut rgba)?;
        Ok(Icon { width, height, rgba })
    }
}
