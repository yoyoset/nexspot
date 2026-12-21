use super::types::{AiTestResult, VisionChatTurn};
use crate::service::config::types::AiConfig;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const DEFAULT_BASE_URL: &str = "https://opencode.ai/inference/go/openai/v1";
const DEFAULT_MODEL: &str = "deepseek-v4.1-flash";

fn opencode_session_id() -> &'static str {
    static SESSION_ID: OnceLock<String> = OnceLock::new();
    SESSION_ID.get_or_init(|| format!("nexspot-{}", uuid::Uuid::new_v4()))
}

fn build_post_request(
    client: &reqwest::Client,
    endpoint: &str,
    api_key: &str,
) -> reqwest::RequestBuilder {
    let req = client.post(endpoint).bearer_auth(api_key);
    if endpoint.contains("opencode.ai") {
        req.header("x-opencode-session", opencode_session_id())
    } else {
        req
    }
}

/// 归一化用户填写的 Base URL 至标准 OpenAI `/chat/completions` 完整路径。
/// 兼容 OpenCode Go 的 `/inference/go/openai/v1`、简写 `/inference/go` 及通用 `/v1` 服务。
pub fn resolve_chat_completions_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    let base = if trimmed.is_empty() {
        DEFAULT_BASE_URL
    } else {
        trimmed
    };

    if base.ends_with("/chat/completions") {
        base.to_string()
    } else if base.ends_with("/inference/go") || base.ends_with("/inference") {
        format!("{base}/openai/v1/chat/completions")
    } else if base.ends_with("/v1") {
        format!("{base}/chat/completions")
    } else {
        format!("{base}/v1/chat/completions")
    }
}

fn build_http_client(timeout_secs: u64) -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("NexSpot")
        .build()?)
}

pub async fn chat_with_image(
    cfg: &AiConfig,
    system_prompt: &str,
    image_data_url: &str,
    turns: &[VisionChatTurn],
) -> anyhow::Result<String> {
    let api_key = cfg.api_key.trim();
    if api_key.is_empty() {
        anyhow::bail!("尚未配置 AI API Key，请前往「设置 → AI 服务」填写");
    }
    let model = if cfg.model.trim().is_empty() {
        DEFAULT_MODEL
    } else {
        cfg.model.trim()
    };
    let endpoint = resolve_chat_completions_url(&cfg.base_url);

    let mut messages = Vec::with_capacity(turns.len() + 2);
    if !system_prompt.trim().is_empty() {
        messages.push(json!({
            "role": "system",
            "content": system_prompt.trim()
        }));
    }

    for (idx, turn) in turns.iter().enumerate() {
        if idx == 0 && turn.role == "user" {
            messages.push(json!({
                "role": "user",
                "content": [
                    {
                        "type": "image_url",
                        "image_url": { "url": image_data_url }
                    },
                    {
                        "type": "text",
                        "text": turn.content
                    }
                ]
            }));
        } else {
            messages.push(json!({
                "role": turn.role,
                "content": turn.content
            }));
        }
    }

    // 仅发送标准 { model, messages }，兼容推理模型（部分推理模型禁用 temperature 参数）
    let body = json!({
        "model": model,
        "messages": messages
    });

    log::info!("[AI] POST {} (model={})", endpoint, model);
    let client = build_http_client(60)?;
    let resp = build_post_request(&client, &endpoint, api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format_network_error(&e))?;

    let status = resp.status();
    let raw_text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        anyhow::bail!("{}", format_http_error(status, &raw_text, model));
    }

    extract_assistant_text(&raw_text)
}

pub async fn test_connection(cfg: &AiConfig) -> AiTestResult {
    let model = if cfg.model.trim().is_empty() {
        DEFAULT_MODEL.to_string()
    } else {
        cfg.model.trim().to_string()
    };
    let api_key = cfg.api_key.trim();
    if api_key.is_empty() {
        return AiTestResult {
            ok: false,
            model,
            latency_ms: 0,
            message: "请先填写 API Key".to_string(),
        };
    }

    let endpoint = resolve_chat_completions_url(&cfg.base_url);
    let started = Instant::now();
    let client = match build_http_client(20) {
        Ok(c) => c,
        Err(e) => {
            return AiTestResult {
                ok: false,
                model,
                latency_ms: 0,
                message: format!("HTTP 客户端初始化失败: {e}"),
            };
        }
    };

    let body = json!({
        "model": model,
        "messages": [{ "role": "user", "content": "Reply with OK only." }],
        "max_tokens": 16
    });

    match build_post_request(&client, &endpoint, api_key)
        .json(&body)
        .send()
        .await
    {
        Ok(resp) => {
            let latency_ms = started.elapsed().as_millis();
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if status.is_success() {
                AiTestResult {
                    ok: true,
                    model,
                    latency_ms,
                    message: format!("连接正常（{latency_ms} ms）"),
                }
            } else {
                AiTestResult {
                    ok: false,
                    model: model.clone(),
                    latency_ms,
                    message: format_http_error(status, &text, &model),
                }
            }
        }
        Err(e) => AiTestResult {
            ok: false,
            model,
            latency_ms: started.elapsed().as_millis(),
            message: format_network_error(&e).to_string(),
        },
    }
}

fn extract_assistant_text(raw_body: &str) -> anyhow::Result<String> {
    let v: Value = serde_json::from_str(raw_body)
        .map_err(|e| anyhow::anyhow!("AI 响应不是合法 JSON: {e}"))?;
    let msg = v
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .ok_or_else(|| anyhow::anyhow!("AI 响应缺少 choices[0].message 字段"))?;

    if let Some(s) = msg.get("content").and_then(|c| c.as_str()) {
        if !s.trim().is_empty() {
            return Ok(s.to_string());
        }
    }
    if let Some(arr) = msg.get("content").and_then(|c| c.as_array()) {
        let joined: String = arr
            .iter()
            .filter_map(|part| part.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
        }
    }
    anyhow::bail!("AI 返回了空内容")
}

fn format_network_error(err: &reqwest::Error) -> anyhow::Error {
    if err.is_timeout() {
        anyhow::anyhow!("请求 AI 服务超时，请检查网络连接或稍后重试")
    } else if err.is_connect() {
        anyhow::anyhow!("无法连接到 AI 服务端点，请核对 Base URL 与网络代理设置")
    } else {
        anyhow::anyhow!("网络请求失败: {err}")
    }
}

fn format_http_error(status: reqwest::StatusCode, body: &str, model: &str) -> String {
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message").and_then(|m| m.as_str()).map(String::from))
                .or_else(|| v.get("message").and_then(|m| m.as_str()).map(String::from))
        })
        .unwrap_or_else(|| body.chars().take(180).collect());

    match status.as_u16() {
        401 | 403 => format!("鉴权失败 ({status})：请检查 API Key 或 OpenCode Go 订阅权限。{detail}"),
        404 => format!("接口或模型不存在 ({status})：请确认 Base URL 与模型 ID `{model}`。{detail}"),
        429 => format!("请求受限或额度不足 ({status})：{detail}"),
        _ => format!("AI 服务错误 ({status})：{detail}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_url_handles_opencode_and_openai_variants() {
        assert_eq!(
            resolve_chat_completions_url(""),
            "https://opencode.ai/inference/go/openai/v1/chat/completions"
        );
        assert_eq!(
            resolve_chat_completions_url("https://opencode.ai/inference/go/openai/v1/"),
            "https://opencode.ai/inference/go/openai/v1/chat/completions"
        );
        assert_eq!(
            resolve_chat_completions_url("https://opencode.ai/inference/go"),
            "https://opencode.ai/inference/go/openai/v1/chat/completions"
        );
        assert_eq!(
            resolve_chat_completions_url("https://api.openai.com/v1"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            resolve_chat_completions_url("https://example.com/custom/chat/completions"),
            "https://example.com/custom/chat/completions"
        );
    }

    #[test]
    fn extract_assistant_text_supports_string_and_part_arrays() {
        let s1 = r#"{"choices":[{"message":{"content":"hello world","reasoning_content":"step 1"}}]}"#;
        assert_eq!(extract_assistant_text(s1).unwrap(), "hello world");

        let s2 = r#"{"choices":[{"message":{"content":[{"type":"text","text":"part A"},{"type":"text","text":"part B"}]}}]}"#;
        assert_eq!(extract_assistant_text(s2).unwrap(), "part A\npart B");
    }

    #[tokio::test]
    async fn missing_api_key_fails_fast_with_human_readable_guidance() {
        let cfg = AiConfig::default();
        let res = test_connection(&cfg).await;
        assert!(!res.ok);
        assert!(res.message.contains("API Key"));

        let err = chat_with_image(&cfg, "", "data:image/png;base64,AA==", &[])
            .await
            .unwrap_err();
        assert!(err.to_string().contains("API Key"));
    }

    #[test]
    fn http_error_formatter_classifies_401_404_429_clearly() {
        let msg401 = format_http_error(
            reqwest::StatusCode::UNAUTHORIZED,
            r#"{"error":{"message":"invalid token"}}"#,
            "deepseek-v4.1-flash",
        );
        assert!(msg401.contains("鉴权失败") && msg401.contains("invalid token"));

        let msg404 = format_http_error(
            reqwest::StatusCode::NOT_FOUND,
            r#"{"error":{"message":"model not found"}}"#,
            "unknown-v1",
        );
        assert!(msg404.contains("unknown-v1"));
    }
}
