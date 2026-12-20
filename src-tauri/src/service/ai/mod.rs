pub mod capture;
pub mod client;
pub mod parser;
pub mod types;
pub mod windows;

use crate::app_state::AppState;
use crate::service::config::types::AiConfig;
use std::sync::{OnceLock, RwLock};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, State};
use types::{AiTestResult, AskSessionPayload, TranslateSessionPayload, VisionChatTurn};

#[derive(Default)]
struct VisionSessionStore {
    translate: Option<TranslateSessionPayload>,
    ask: Option<AskSessionPayload>,
    api_image_data_url: Option<String>,
}

fn store() -> &'static RwLock<VisionSessionStore> {
    static STORE: OnceLock<RwLock<VisionSessionStore>> = OnceLock::new();
    STORE.get_or_init(|| RwLock::new(VisionSessionStore::default()))
}

fn read_ai_config(app: &AppHandle) -> AiConfig {
    let state = app.state::<AppState>();
    let cfg = state.config_state.lock().unwrap_or_else(|e| e.into_inner());
    cfg.config.ai.clone()
}

fn close_capture_overlay(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut mgr = state
        .overlay_manager
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    mgr.close_and_reset();
}

#[tauri::command]
pub async fn execute_translate(app: AppHandle) -> Result<(), String> {
    let frozen = capture::extract_frozen_selection(&app).map_err(|e| e.to_string())?;
    let ai_cfg = read_ai_config(&app);
    let started = Instant::now();

    let is_missing_key = ai_cfg.api_key.trim().is_empty();
    let initial = TranslateSessionPayload {
        status: if is_missing_key { "missing_key" } else { "loading" }.to_string(),
        image_data_url: frozen.preview_data_url.clone(),
        logical_width: frozen.logical_w,
        logical_height: frozen.logical_h,
        model: ai_cfg.model.clone(),
        target_lang: ai_cfg.target_lang.clone(),
        blocks: Vec::new(),
        full_translated: String::new(),
        message: if is_missing_key {
            "尚未配置 AI API Key".to_string()
        } else {
            String::new()
        },
        duration_ms: 0,
    };

    {
        let mut guard = store().write().unwrap_or_else(|e| e.into_inner());
        guard.translate = Some(initial.clone());
        guard.api_image_data_url = Some(frozen.api_data_url.clone());
    }

    let win = windows::open_translate_window(
        &app,
        frozen.logical_x,
        frozen.logical_y,
        frozen.logical_w,
        frozen.logical_h,
    );
    close_capture_overlay(&app);

    if is_missing_key {
        windows::emit_translate(&win, initial);
        return Ok(());
    }

    let final_payload = run_translate_pipeline(&app, &ai_cfg, frozen, started).await;
    {
        let mut guard = store().write().unwrap_or_else(|e| e.into_inner());
        guard.translate = Some(final_payload.clone());
    }
    if final_payload.status == "ok" && !final_payload.full_translated.is_empty() {
        let snippet: String = final_payload.full_translated.chars().take(50).collect();
        crate::service::activity::log_activity(&app, "translate", None, Some(format!("{snippet}...")));
    }
    windows::emit_translate(&win, final_payload);
    Ok(())
}

async fn run_translate_pipeline(
    app: &AppHandle,
    ai_cfg: &AiConfig,
    frozen: capture::FrozenSelection,
    started: Instant,
) -> TranslateSessionPayload {
    let capture::FrozenSelection {
        rgba,
        preview_data_url,
        api_data_url,
        scale_factor,
        logical_w,
        logical_h,
        ..
    } = frozen;

    let (pw, ph) = rgba.dimensions();
    let anchors = match crate::service::ocr::run_ocr_on_image(app.clone(), rgba).await {
        Ok(ocr_data) => {
            parser::anchors_from_ocr_lines(&ocr_data.lines, pw as f64, ph as f64, scale_factor)
        }
        Err(_) => Vec::new(),
    };

    let prompt = parser::build_translate_prompt(&ai_cfg.target_lang, &anchors);
    let turns = vec![VisionChatTurn {
        role: "user".to_string(),
        content: prompt,
    }];
    let sys = "你是精准的游戏与界面截图原位翻译引擎，严格只输出合法 JSON。";

    match client::chat_with_image(ai_cfg, sys, &api_data_url, &turns).await {
        Ok(raw) => match parser::parse_translate_blocks(&raw, &anchors, logical_w, logical_h) {
            Ok(blocks) if blocks.is_empty() => TranslateSessionPayload {
                status: "no_text".to_string(),
                image_data_url: preview_data_url,
                logical_width: logical_w,
                logical_height: logical_h,
                model: ai_cfg.model.clone(),
                target_lang: ai_cfg.target_lang.clone(),
                blocks: Vec::new(),
                full_translated: String::new(),
                message: "未在选区画面中检测到可翻译文本".to_string(),
                duration_ms: started.elapsed().as_millis(),
            },
            Ok(blocks) => {
                let full_translated = blocks
                    .iter()
                    .map(|b| b.translated.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                TranslateSessionPayload {
                    status: "ok".to_string(),
                    image_data_url: preview_data_url,
                    logical_width: logical_w,
                    logical_height: logical_h,
                    model: ai_cfg.model.clone(),
                    target_lang: ai_cfg.target_lang.clone(),
                    blocks,
                    full_translated,
                    message: String::new(),
                    duration_ms: started.elapsed().as_millis(),
                }
            }
            Err(parse_err) => build_translate_err(
                ai_cfg,
                preview_data_url,
                logical_w,
                logical_h,
                started,
                parse_err.to_string(),
            ),
        },
        Err(api_err) => build_translate_err(
            ai_cfg,
            preview_data_url,
            logical_w,
            logical_h,
            started,
            api_err.to_string(),
        ),
    }
}

fn build_translate_err(
    ai_cfg: &AiConfig,
    preview_data_url: String,
    logical_w: f64,
    logical_h: f64,
    started: Instant,
    msg: String,
) -> TranslateSessionPayload {
    TranslateSessionPayload {
        status: "error".to_string(),
        image_data_url: preview_data_url,
        logical_width: logical_w,
        logical_height: logical_h,
        model: ai_cfg.model.clone(),
        target_lang: ai_cfg.target_lang.clone(),
        blocks: Vec::new(),
        full_translated: String::new(),
        message: msg,
        duration_ms: started.elapsed().as_millis(),
    }
}

#[tauri::command]
pub async fn execute_ai_ask(app: AppHandle) -> Result<(), String> {
    let frozen = capture::extract_frozen_selection(&app).map_err(|e| e.to_string())?;
    let ai_cfg = read_ai_config(&app);
    let is_missing_key = ai_cfg.api_key.trim().is_empty();

    let payload = AskSessionPayload {
        status: if is_missing_key { "missing_key" } else { "ready" }.to_string(),
        image_data_url: frozen.preview_data_url,
        logical_width: frozen.logical_w,
        logical_height: frozen.logical_h,
        model: ai_cfg.model,
        message: if is_missing_key {
            "尚未配置 AI API Key".to_string()
        } else {
            String::new()
        },
    };

    {
        let mut guard = store().write().unwrap_or_else(|e| e.into_inner());
        guard.ask = Some(payload.clone());
        guard.api_image_data_url = Some(frozen.api_data_url);
    }

    let win = windows::open_ask_window(
        &app,
        Some((frozen.logical_x, frozen.logical_y, frozen.logical_w)),
    );
    close_capture_overlay(&app);
    if let Some(w) = &win {
        let _ = w.emit("ai://ask-session", payload);
    }
    Ok(())
}

/// 从已打开的翻译悬浮窗一键把同一张冻结图转入「问 AI」窗口
#[tauri::command]
pub async fn open_translate_in_ai_ask(app: AppHandle) -> Result<(), String> {
    let ai_cfg = read_ai_config(&app);
    let is_missing_key = ai_cfg.api_key.trim().is_empty();
    let payload_opt = {
        let mut guard = store().write().unwrap_or_else(|e| e.into_inner());
        if let Some(tr) = guard.translate.clone() {
            let ask = AskSessionPayload {
                status: if is_missing_key { "missing_key" } else { "ready" }.to_string(),
                image_data_url: tr.image_data_url,
                logical_width: tr.logical_width,
                logical_height: tr.logical_height,
                model: ai_cfg.model,
                message: String::new(),
            };
            guard.ask = Some(ask.clone());
            Some(ask)
        } else {
            None
        }
    };
    let payload = payload_opt.ok_or_else(|| "当前没有可用的截图会话".to_string())?;
    let win = windows::open_ask_window(&app, None);
    if let Some(w) = &win {
        let _ = w.emit("ai://ask-session", payload);
    }
    Ok(())
}

#[tauri::command]
pub fn get_last_translate_session() -> Option<TranslateSessionPayload> {
    store()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .translate
        .clone()
}

#[tauri::command]
pub fn get_last_ask_session() -> Option<AskSessionPayload> {
    store()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .ask
        .clone()
}

#[tauri::command]
pub async fn ai_ask_send(app: AppHandle, history: Vec<VisionChatTurn>) -> Result<String, String> {
    if history.is_empty() {
        return Err("提问内容不能为空".to_string());
    }
    let image_url = {
        let guard = store().read().unwrap_or_else(|e| e.into_inner());
        guard
            .api_image_data_url
            .clone()
            .or_else(|| guard.ask.as_ref().map(|a| a.image_data_url.clone()))
            .ok_or_else(|| "当前会话中未找到截图数据，请重新截图".to_string())?
    };

    let ai_cfg = read_ai_config(&app);
    let sys = if ai_cfg.system_prompt.trim().is_empty() {
        "你是实用的桌面与游戏截图助手。请直接结合图片内容精准回答用户问题（例如评估游戏装备词条优劣、技能搭配建议、报错诊断或界面解读），回答简明清晰。"
    } else {
        ai_cfg.system_prompt.trim()
    };

    let reply = client::chat_with_image(&ai_cfg, sys, &image_url, &history)
        .await
        .map_err(|e| e.to_string())?;

    let snippet: String = reply.chars().take(50).collect();
    crate::service::activity::log_activity(&app, "ai_ask", None, Some(format!("{snippet}...")));
    Ok(reply)
}

#[tauri::command]
pub fn set_ai_config(state: State<'_, AppState>, ai_config: AiConfig) -> Result<(), String> {
    let mut cfg_state = state.config_state.lock().unwrap_or_else(|e| e.into_inner());
    cfg_state.config.ai = ai_config;
    cfg_state.save();
    Ok(())
}

#[tauri::command]
pub async fn test_ai_connection(ai_config: AiConfig) -> Result<AiTestResult, String> {
    Ok(client::test_connection(&ai_config).await)
}

#[tauri::command]
pub fn open_ai_settings_window(app: AppHandle) -> Result<(), String> {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
        let _ = app.emit("nav://open-ai-settings", ());
    }
    Ok(())
}
