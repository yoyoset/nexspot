use super::types::TranslateSessionPayload;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub fn emit_translate(win: &Option<tauri::WebviewWindow>, payload: TranslateSessionPayload) {
    if let Some(w) = win {
        let _ = w.emit("ai://translate-data", payload);
    }
}

pub fn open_translate_window(
    app: &AppHandle,
    logical_x: f64,
    logical_y: f64,
    logical_w: f64,
    logical_h: f64,
) -> Option<tauri::WebviewWindow> {
    let label = "ai-translate";
    if let Some(existing) = app.get_webview_window(label) {
        let _ = existing.close();
    }
    let url = WebviewUrl::App("index.html#ai-translate".into());
    // 为独立顶栏(36px)预留独立空间，保证原图与译文区域不被顶部按钮遮挡
    let header_h = 36.0;
    let win = WebviewWindowBuilder::new(app, label, url)
        .title("NexSpot Translate")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .resizable(true)
        .min_inner_size(260.0, 132.0)
        .inner_size(logical_w.max(260.0), (logical_h + header_h).max(132.0))
        .position(logical_x, (logical_y - header_h).max(0.0))
        .build()
        .ok();
    if let Some(w) = &win {
        let _ = w.set_focus();
    }
    win
}

pub fn open_ask_window(
    app: &AppHandle,
    anchor: Option<(f64, f64, f64)>,
) -> Option<tauri::WebviewWindow> {
    let label = "ai-ask";
    if let Some(existing) = app.get_webview_window(label) {
        let _ = existing.close();
    }
    let url = WebviewUrl::App("index.html#ai-ask".into());
    let (win_w, win_h) = (430.0, 540.0);
    let mut builder = WebviewWindowBuilder::new(app, label, url)
        .title("NexSpot Ask AI")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .resizable(true)
        .min_inner_size(350.0, 400.0)
        .inner_size(win_w, win_h);

    if let Some((ax, ay, aw)) = anchor {
        builder = builder.position(ax + aw + 12.0, ay.max(24.0));
    } else {
        builder = builder.center();
    }

    let win = builder.build().ok();
    if let Some(w) = &win {
        if anchor.is_some() {
            clamp_window_into_monitor(app, w, win_w, win_h);
        }
        let _ = w.set_focus();
    }
    win
}

fn clamp_window_into_monitor(app: &AppHandle, win: &tauri::WebviewWindow, win_w: f64, win_h: f64) {
    if let Ok(pos) = win.outer_position() {
        if let Ok(Some(mon)) = app.monitor_from_point(pos.x as f64, pos.y as f64) {
            let sf = mon.scale_factor();
            let mx = mon.position().x as f64 / sf;
            let my = mon.position().y as f64 / sf;
            let mw = mon.size().width as f64 / sf;
            let mh = mon.size().height as f64 / sf;
            let lx = (pos.x as f64 / sf).clamp(mx + 12.0, (mx + mw - win_w - 12.0).max(mx + 12.0));
            let ly = (pos.y as f64 / sf).clamp(my + 12.0, (my + mh - win_h - 12.0).max(my + 12.0));
            let _ = win.set_position(tauri::LogicalPosition::new(lx, ly));
        }
    }
}
