use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranslateBlock {
    pub source: String,
    pub translated: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrAnchor {
    pub id: usize,
    pub text: String,
    /// 0..1000 归一化框 [x, y, w, h]
    pub box_norm: [i32; 4],
    /// 选区逻辑像素坐标 (x, y, w, h)
    pub logical_rect: (f64, f64, f64, f64),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VisionChatTurn {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateSessionPayload {
    /// "loading" | "ok" | "missing_key" | "no_text" | "error"
    pub status: String,
    pub image_data_url: String,
    pub logical_width: f64,
    pub logical_height: f64,
    pub model: String,
    pub target_lang: String,
    pub blocks: Vec<TranslateBlock>,
    pub full_translated: String,
    pub message: String,
    pub duration_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskSessionPayload {
    /// "ready" | "missing_key" | "error"
    pub status: String,
    pub image_data_url: String,
    pub logical_width: f64,
    pub logical_height: f64,
    pub model: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiTestResult {
    pub ok: bool,
    pub model: String,
    pub latency_ms: u128,
    pub message: String,
}
