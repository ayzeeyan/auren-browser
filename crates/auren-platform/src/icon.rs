//! Site icons: from the PNG the runtime hands over to pixels, with Windows' own decoder.

use auren_ui::Icon;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream};
use windows::core::Result;

/// Icons are drawn at 16 points, so this is enough for a display at 300%.
const LARGEST: u32 = 48;

pub fn decode(stream: &IStream) -> Result<Icon> {
    // SAFETY: COM is initialised on this thread, and every out-pointer and buffer is a local that
    // outlives the call it is passed to.
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromStream(stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height)?;
        let longest = width.max(height).max(1);
        if longest > LARGEST {
            let scale = |side: u32| (side.saturating_mul(LARGEST) / longest).max(1);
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
