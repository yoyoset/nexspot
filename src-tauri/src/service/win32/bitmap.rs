use std::ffi::c_void;
use std::path::Path;
use windows::Win32::Graphics::Gdi::{
    GetDIBits, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};

pub fn save_bitmap_to_file(
    hbitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    path: &Path,
    quality: u8,
) -> anyhow::Result<()> {
    unsafe {
        // 1. Get BITMAP info
        let mut bmp = BITMAP::default();
        let get_obj_res = GetObjectW(
            windows::Win32::Graphics::Gdi::HGDIOBJ(hbitmap.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut c_void),
        );

        if get_obj_res == 0 {
            anyhow::bail!("Failed to get bitmap object");
        }

        let width = bmp.bmWidth;
        let height = bmp.bmHeight;

        // 2. Prepare BITMAPINFO
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // Top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        // 3. Get Bits
        let hdc = windows::Win32::Graphics::Gdi::GetDC(None);
        if hdc.is_invalid() {
            anyhow::bail!("Failed to get DC for saving");
        }

        let mut pixels: Vec<u8> = vec![0; (width * height * 4) as usize];

        let lines = GetDIBits(
            hdc,
            hbitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        );

        windows::Win32::Graphics::Gdi::ReleaseDC(None, hdc);

        if lines == 0 {
            anyhow::bail!("Failed to get DI bits");
        }

        // 4. Save using image crate
        let extension = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("png")
            .to_lowercase();

        if extension == "jpg" || extension == "jpeg" {
            // JPEG needs RGB, so we convert BGRA to RGB
            let mut rgb_pixels = Vec::with_capacity((width * height * 3) as usize);
            for chunk in pixels.chunks_exact(4) {
                rgb_pixels.push(chunk[2]); // R
                rgb_pixels.push(chunk[1]); // G
                rgb_pixels.push(chunk[0]); // B
            }

            let mut file = std::fs::File::create(path)?;
            let mut encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, quality);
            encoder.encode_image(
                &image::ImageBuffer::<image::Rgb<u8>, _>::from_raw(
                    width as u32,
                    height as u32,
                    rgb_pixels,
                )
                .unwrap(),
            )?;
        } else {
            bgra_to_opaque_rgba(&mut pixels);

            image::save_buffer(
                path,
                &pixels,
                width as u32,
                height as u32,
                image::ColorType::Rgba8,
            )?;
        }

        Ok(())
    }
}

pub fn bitmap_to_bytes(
    hbitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    format: image::ImageFormat,
    quality: u8,
) -> anyhow::Result<Vec<u8>> {
    unsafe {
        // 1. Get BITMAP info
        let mut bmp = BITMAP::default();
        let get_obj_res = GetObjectW(
            windows::Win32::Graphics::Gdi::HGDIOBJ(hbitmap.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut c_void),
        );

        if get_obj_res == 0 {
            anyhow::bail!("Failed to get bitmap object");
        }

        let width = bmp.bmWidth;
        let height = bmp.bmHeight;

        // 2. Prepare BITMAPINFO
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // Top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        // 3. Get Bits
        let hdc = windows::Win32::Graphics::Gdi::GetDC(None);
        if hdc.is_invalid() {
            anyhow::bail!("Failed to get DC for retrieval");
        }

        let mut pixels: Vec<u8> = vec![0; (width * height * 4) as usize];
        let lines = GetDIBits(
            hdc,
            hbitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        );

        windows::Win32::Graphics::Gdi::ReleaseDC(None, hdc);

        if lines == 0 {
            anyhow::bail!("Failed to get DI bits");
        }

        // 4. Encode
        let mut buffer = std::io::Cursor::new(Vec::new());
        if format == image::ImageFormat::Jpeg {
            let mut rgb_pixels = Vec::with_capacity((width * height * 3) as usize);
            for chunk in pixels.chunks_exact(4) {
                rgb_pixels.push(chunk[2]); // R
                rgb_pixels.push(chunk[1]); // G
                rgb_pixels.push(chunk[0]); // B
            }
            let mut encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buffer, quality);
            encoder.encode_image(
                &image::ImageBuffer::<image::Rgb<u8>, _>::from_raw(
                    width as u32,
                    height as u32,
                    rgb_pixels,
                )
                .unwrap(),
            )?;
        } else {
            bgra_to_opaque_rgba(&mut pixels);

            image::write_buffer_with_format(
                &mut buffer,
                &pixels,
                width as u32,
                height as u32,
                image::ColorType::Rgba8,
                format,
            )?;
        }

        Ok(buffer.into_inner())
    }
}

pub fn bitmap_to_rgba_image(
    hbitmap: windows::Win32::Graphics::Gdi::HBITMAP,
) -> anyhow::Result<image::RgbaImage> {
    unsafe {
        let mut bmp = BITMAP::default();
        GetObjectW(
            windows::Win32::Graphics::Gdi::HGDIOBJ(hbitmap.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut c_void),
        );

        let width = bmp.bmWidth;
        let height = bmp.bmHeight;

        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let hdc = windows::Win32::Graphics::Gdi::GetDC(None);
        let mut pixels: Vec<u8> = vec![0; (width * height * 4) as usize];
        GetDIBits(
            hdc,
            hbitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        );
        windows::Win32::Graphics::Gdi::ReleaseDC(None, hdc);

        bgra_to_opaque_rgba(&mut pixels);

        image::RgbaImage::from_raw(width as u32, height as u32, pixels)
            .ok_or_else(|| anyhow::anyhow!("Failed to create RgbaImage from raw pixels"))
    }
}

/// GDI `GetDIBits` (`BI_RGB` 32-bit) 返回的第四字节 alpha 恒为 0，
/// 转换为 RGBA8 时必须同时强制 alpha=255，否则导出 PNG / DataURL 会变成全透明图。
pub(crate) fn bgra_to_opaque_rgba(pixels: &mut [u8]) {
    for chunk in pixels.chunks_exact_mut(4) {
        chunk.swap(0, 2);
        chunk[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::bgra_to_opaque_rgba;

    #[test]
    fn bgra_to_opaque_rgba_swaps_channels_and_forces_full_alpha() {
        let mut raw = vec![10u8, 20, 30, 0, 100, 150, 200, 12];
        bgra_to_opaque_rgba(&mut raw);
        assert_eq!(raw, vec![30, 20, 10, 255, 200, 150, 100, 255]);
    }
}
