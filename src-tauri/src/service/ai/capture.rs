use base64::Engine as _;
use std::io::Cursor;
use tauri::AppHandle;
use windows::Win32::Foundation::RECT;

pub struct FrozenSelection {
    pub rgba: image::RgbaImage,
    pub preview_data_url: String,
    pub api_data_url: String,
    pub scale_factor: f64,
    pub logical_x: f64,
    pub logical_y: f64,
    pub logical_w: f64,
    pub logical_h: f64,
}

/// 直接从 OverlayState 已冻结的快照缓冲裁剪选区（不隐藏覆盖层重截实时屏幕，防止游戏悬浮词条失焦消失）
pub fn extract_frozen_selection(app: &AppHandle) -> anyhow::Result<FrozenSelection> {
    use tauri::Manager;
    let state_arc = {
        let app_state = app.state::<crate::app_state::AppState>();
        let mgr = app_state
            .overlay_manager
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        mgr.state.clone()
    };

    let (sel, cap_x, cap_y, canvas_w, canvas_h, vello_bg, gdi_crop) = {
        let s = state_arc
            .read()
            .map_err(|_| anyhow::anyhow!("Overlay state lock poisoned"))?;
        let sel = s
            .selection
            .ok_or_else(|| anyhow::anyhow!("当前没有激活的截图选区"))?;
        let gdi_crop = if let Some(hbm) = s.gdi.hbitmap_bright.as_ref() {
            crop_gdi_hbitmap(hbm.0, sel, s.capture_x, s.capture_y).ok()
        } else {
            None
        };
        (
            sel,
            s.capture_x,
            s.capture_y,
            s.width,
            s.height,
            s.vello.background.clone(),
            gdi_crop,
        )
    };

    let sel_w = sel.right - sel.left;
    let sel_h = sel.bottom - sel.top;
    if sel_w <= 2 || sel_h <= 2 {
        anyhow::bail!("选区尺寸过小");
    }

    let rgba = if let Some(vello_img) = vello_bg {
        crop_vello_rgba(&vello_img, canvas_w, canvas_h, cap_x, cap_y, sel)?
    } else if let Some(img) = gdi_crop {
        img
    } else {
        capture_screen_fallback(sel)?
    };

    let monitor = app
        .monitor_from_point(sel.left as f64, sel.top as f64)
        .ok()
        .flatten();
    let scale_factor = monitor.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);

    let preview_data_url = encode_png_data_url(&rgba)?;
    let api_data_url = encode_api_image_data_url(&rgba, &preview_data_url)?;

    Ok(FrozenSelection {
        rgba,
        preview_data_url,
        api_data_url,
        scale_factor,
        logical_x: sel.left as f64 / scale_factor,
        logical_y: sel.top as f64 / scale_factor,
        logical_w: sel_w as f64 / scale_factor,
        logical_h: sel_h as f64 / scale_factor,
    })
}

fn crop_vello_rgba(
    vello_img: &vello::peniko::ImageData,
    canvas_w: i32,
    canvas_h: i32,
    cap_x: i32,
    cap_y: i32,
    sel: RECT,
) -> anyhow::Result<image::RgbaImage> {
    let width = (sel.right - sel.left).max(1);
    let height = (sel.bottom - sel.top).max(1);
    let local_left = sel.left - cap_x;
    let local_top = sel.top - cap_y;
    let stride = (canvas_w.max(0) as usize) * 4;
    let full = vello_img.data.as_ref();
    let row_bytes = (width as usize) * 4;
    let mut out = Vec::with_capacity(row_bytes * (height as usize));

    for y in 0..height {
        let sy = local_top + y;
        let mut copied = false;
        if sy >= 0 && sy < canvas_h && local_left >= 0 && local_left + width <= canvas_w {
            let start = (sy as usize) * stride + (local_left as usize) * 4;
            if start + row_bytes <= full.len() {
                out.extend_from_slice(&full[start..start + row_bytes]);
                copied = true;
            }
        }
        if !copied {
            out.extend(std::iter::repeat(0u8).take(row_bytes));
        }
    }
    for px in out.chunks_exact_mut(4) {
        px[3] = 255;
    }
    image::RgbaImage::from_raw(width as u32, height as u32, out)
        .ok_or_else(|| anyhow::anyhow!("Failed to construct cropped Vello image"))
}

fn crop_gdi_hbitmap(
    src_hbm: windows::Win32::Graphics::Gdi::HBITMAP,
    sel: RECT,
    cap_x: i32,
    cap_y: i32,
) -> anyhow::Result<image::RgbaImage> {
    use crate::service::win32::{bitmap, gdi};
    let width = sel.right - sel.left;
    let height = sel.bottom - sel.top;
    if width <= 0 || height <= 0 {
        anyhow::bail!("Invalid GDI selection size");
    }
    let hdc_screen = gdi::get_dc(None)?;
    let hdc_src = gdi::create_compatible_dc(Some(&hdc_screen))?;
    let prev_src = gdi::select_object(&hdc_src, windows::Win32::Graphics::Gdi::HGDIOBJ(src_hbm.0))?;

    let hdc_dst = gdi::create_compatible_dc(Some(&hdc_screen))?;
    let hbm_dst = gdi::create_compatible_bitmap(&hdc_screen, width, height)?;
    let prev_dst = gdi::select_object(
        &hdc_dst,
        windows::Win32::Graphics::Gdi::HGDIOBJ(hbm_dst.0 .0),
    )?;

    let blt_res = gdi::bit_blt(
        &hdc_dst,
        0,
        0,
        width,
        height,
        &hdc_src,
        sel.left - cap_x,
        sel.top - cap_y,
        windows::Win32::Graphics::Gdi::SRCCOPY,
    );

    let _ = gdi::select_object(&hdc_dst, prev_dst);
    let _ = gdi::select_object(&hdc_src, prev_src);
    gdi::release_dc(None, hdc_screen);
    blt_res?;

    bitmap::bitmap_to_rgba_image(hbm_dst.0)
}

fn capture_screen_fallback(rect: RECT) -> anyhow::Result<image::RgbaImage> {
    use crate::service::win32::{bitmap, gdi};
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let hdc_screen = gdi::get_dc(None)?;
    let hdc_mem = gdi::create_compatible_dc(Some(&hdc_screen))?;
    let hbm = gdi::create_compatible_bitmap(&hdc_screen, width, height)?;
    let prev = gdi::select_object(&hdc_mem, windows::Win32::Graphics::Gdi::HGDIOBJ(hbm.0 .0))?;
    let rop =
        windows::Win32::Graphics::Gdi::ROP_CODE(windows::Win32::Graphics::Gdi::SRCCOPY.0 | 0x40000000);
    let res = gdi::bit_blt(&hdc_mem, 0, 0, width, height, &hdc_screen, rect.left, rect.top, rop);
    let _ = gdi::select_object(&hdc_mem, prev);
    gdi::release_dc(None, hdc_screen);
    res?;
    bitmap::bitmap_to_rgba_image(hbm.0)
}

fn encode_png_data_url(rgba: &image::RgbaImage) -> anyhow::Result<String> {
    let mut buf = Cursor::new(Vec::new());
    rgba.write_to(&mut buf, image::ImageFormat::Png)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
    Ok(format!("data:image/png;base64,{b64}"))
}

fn encode_api_image_data_url(
    rgba: &image::RgbaImage,
    existing_png_url: &str,
) -> anyhow::Result<String> {
    let (w, h) = rgba.dimensions();
    let max_side = w.max(h);
    if max_side <= 1920 {
        return Ok(existing_png_url.to_string());
    }
    let ratio = 1920.0 / (max_side as f64);
    let nw = ((w as f64 * ratio).round() as u32).max(1);
    let nh = ((h as f64 * ratio).round() as u32).max(1);
    let resized = image::imageops::resize(rgba, nw, nh, image::imageops::FilterType::Triangle);
    encode_png_data_url(&resized)
}
