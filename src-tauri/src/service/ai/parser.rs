use super::types::{OcrAnchor, TranslateBlock};
use crate::service::ocr::OcrLine;
use serde::Deserialize;

/// 将本地 OCR 行级识别结果转换为 0..1000 归一化几何锚点与逻辑像素框
pub fn anchors_from_ocr_lines(
    lines: &[OcrLine],
    physical_w: f64,
    physical_h: f64,
    scale_factor: f64,
) -> Vec<OcrAnchor> {
    if physical_w <= 1.0 || physical_h <= 1.0 || scale_factor <= 0.0 {
        return Vec::new();
    }
    let mut anchors = Vec::new();
    for line in lines {
        if line.text.trim().is_empty() || line.words.is_empty() {
            continue;
        }
        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;
        for w in &line.words {
            min_x = min_x.min(w.x);
            min_y = min_y.min(w.y);
            max_x = max_x.max(w.x + w.width);
            max_y = max_y.max(w.y + w.height);
        }
        if max_x <= min_x || max_y <= min_y {
            continue;
        }
        let nx = ((min_x / physical_w) * 1000.0).round().clamp(0.0, 1000.0) as i32;
        let ny = ((min_y / physical_h) * 1000.0).round().clamp(0.0, 1000.0) as i32;
        let nw = (((max_x - min_x) / physical_w) * 1000.0)
            .round()
            .clamp(1.0, 1000.0) as i32;
        let nh = (((max_y - min_y) / physical_h) * 1000.0)
            .round()
            .clamp(1.0, 1000.0) as i32;

        let id = anchors.len() + 1;
        anchors.push(OcrAnchor {
            id,
            text: line.text.trim().to_string(),
            box_norm: [nx, ny, nw, nh],
            logical_rect: (
                min_x / scale_factor,
                min_y / scale_factor,
                (max_x - min_x) / scale_factor,
                (max_y - min_y) / scale_factor,
            ),
        });
    }
    anchors
}

pub fn build_translate_prompt(target_lang: &str, anchors: &[OcrAnchor]) -> String {
    let lang = if target_lang.trim().is_empty() {
        "简体中文"
    } else {
        target_lang.trim()
    };

    if anchors.is_empty() {
        return format!(
            "请识别图片中的所有可见文字（游戏装备词条、技能说明、菜单或对话），结合画面语境自然准确地翻译为{lang}（保留数值、百分比与符号）。\n\
             只输出严格合法的 JSON，禁止附加任何解释或 Markdown：\n\
             {{\"blocks\":[{{\"source\":\"原文\",\"translated\":\"译文\",\"box\":[x,y,w,h]}}]}}\n\
             其中 box 为该行/块在图片中的相对位置（0 到 1000 整数）：x=左边界, y=上边界, w=宽度, h=高度。\n\
             若图中没有任何可翻译文字，输出 {{\"blocks\":[]}}。"
        );
    }

    let mut anchor_lines = String::new();
    for a in anchors.iter().take(60) {
        let [x, y, w, h] = a.box_norm;
        anchor_lines.push_str(&format!(
            "- id={} box=[{},{},{},{}] hint={:?}\n",
            a.id, x, y, w, h, a.text
        ));
    }

    format!(
        "请结合图片画面语境（如游戏装备词条、UI 菜单、剧情对话），将图中文字准确翻译为{lang}（保留数值、+号与百分比）。\n\
         下方是本地 OCR 预检出的候选行锚点（hint 可能有个别字符误识，请以图片真实画面为准修正）：\n\
         {anchor_lines}\n\
         规则：\n\
         1. 若某锚点对应图中真实文本，请在返回项中保留对应 \"id\" 并复用其 box。\n\
         2. 若图片中还有锚点漏检的重要文字（如艺术字标题/按钮），请补充输出 \"id\": null 并给出 0..1000 归一化 \"box\": [x,y,w,h]（左、上、宽、高）。\n\
         3. 若某行本身已是{lang}或仅为无意义纯符号，可跳过不输出。\n\
         只输出严格合法的 JSON，不要任何额外说明：\n\
         {{\"blocks\":[{{\"id\":1,\"source\":\"原文\",\"translated\":\"译文\",\"box\":[x,y,w,h]}}]}}"
    )
}

#[derive(Debug, Deserialize)]
struct RawTranslateEnvelope {
    #[serde(default)]
    blocks: Vec<RawBlock>,
}

#[derive(Debug, Deserialize)]
struct RawBlock {
    #[serde(default)]
    id: Option<usize>,
    #[serde(default)]
    source: String,
    #[serde(default)]
    translated: String,
    #[serde(default, rename = "box")]
    bbox: Option<[f64; 4]>,
}

pub fn parse_translate_blocks(
    raw: &str,
    anchors: &[OcrAnchor],
    logical_w: f64,
    logical_h: f64,
) -> anyhow::Result<Vec<TranslateBlock>> {
    let cleaned = strip_thinking_and_fences(raw);
    let raw_blocks = parse_raw_block_list(&cleaned)?;
    let mut out = Vec::with_capacity(raw_blocks.len());

    for item in raw_blocks {
        let translated = item.translated.trim().to_string();
        if translated.is_empty() {
            continue;
        }
        let matched_anchor = item
            .id
            .and_then(|id| anchors.iter().find(|a| a.id == id));

        let (x, y, w, h, fallback_src) = if let Some(anchor) = matched_anchor {
            let (ax, ay, aw, ah) = anchor.logical_rect;
            (ax, ay, aw, ah, anchor.text.as_str())
        } else if let Some(b) = item.bbox {
            let (bx, by, bw, bh) = normalize_box_to_logical(b, logical_w, logical_h);
            (bx, by, bw, bh, "")
        } else {
            continue;
        };

        if w < 2.0 || h < 2.0 {
            continue;
        }
        let source = if item.source.trim().is_empty() {
            fallback_src.to_string()
        } else {
            item.source.trim().to_string()
        };

        out.push(TranslateBlock {
            source,
            translated,
            x,
            y,
            width: w,
            height: h,
        });
    }

    Ok(out)
}

fn strip_thinking_and_fences(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    // 剥离推理模型可能附带的 <think>...</think>
    while let (Some(start), Some(end)) = (s.find("<think>"), s.find("</think>")) {
        if end > start {
            s.replace_range(start..end + "</think>".len(), "");
        } else {
            break;
        }
    }
    s.trim().to_string()
}

fn parse_raw_block_list(cleaned: &str) -> anyhow::Result<Vec<RawBlock>> {
    if let (Some(obj_start), Some(obj_end)) = (cleaned.find('{'), cleaned.rfind('}')) {
        if obj_end > obj_start {
            let slice = &cleaned[obj_start..=obj_end];
            if let Ok(env) = serde_json::from_str::<RawTranslateEnvelope>(slice) {
                return Ok(env.blocks);
            }
        }
    }
    if let (Some(arr_start), Some(arr_end)) = (cleaned.find('['), cleaned.rfind(']')) {
        if arr_end > arr_start {
            let slice = &cleaned[arr_start..=arr_end];
            if let Ok(list) = serde_json::from_str::<Vec<RawBlock>>(slice) {
                return Ok(list);
            }
        }
    }
    anyhow::bail!("AI 返回的数据不是有效的翻译 JSON 结构")
}

fn normalize_box_to_logical(b: [f64; 4], logical_w: f64, logical_h: f64) -> (f64, f64, f64, f64) {
    let x = b[0].clamp(0.0, 995.0);
    let y = b[1].clamp(0.0, 995.0);
    // 兼容少量模型误输出 [x1, y1, x2, y2] 的情况：若 x + w > 1030 且 b[2] > x，则按右/下边界折算宽高
    let w_norm = if x + b[2] > 1030.0 && b[2] > x {
        (b[2] - x).clamp(10.0, 1000.0 - x)
    } else {
        b[2].clamp(10.0, 1000.0 - x)
    };
    let h_norm = if y + b[3] > 1030.0 && b[3] > y {
        (b[3] - y).clamp(10.0, 1000.0 - y)
    } else {
        b[3].clamp(10.0, 1000.0 - y)
    };

    (
        (x / 1000.0) * logical_w,
        (y / 1000.0) * logical_h,
        (w_norm / 1000.0) * logical_w,
        (h_norm / 1000.0) * logical_h,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::ocr::OcrWord;

    #[test]
    fn anchors_and_parser_preserve_exact_ocr_logical_coordinates() {
        let lines = vec![OcrLine {
            text: "+15% Critical Strike Chance".to_string(),
            words: vec![
                OcrWord {
                    text: "+15%".to_string(),
                    x: 30.0,
                    y: 60.0,
                    width: 50.0,
                    height: 24.0,
                },
                OcrWord {
                    text: "Critical".to_string(),
                    x: 88.0,
                    y: 60.0,
                    width: 152.0,
                    height: 24.0,
                },
            ],
        }];
        let anchors = anchors_from_ocr_lines(&lines, 600.0, 300.0, 1.5);
        assert_eq!(anchors.len(), 1);
        assert_eq!(anchors[0].logical_rect, (20.0, 40.0, 140.0, 16.0));

        let raw = r#"<think>checking item stats</think>```json
        {"blocks":[{"id":1,"source":"+15% Critical Strike Chance","translated":"+15% 暴击率","box":[50,200,350,80]}]}
        ```"#;
        let blocks = parse_translate_blocks(raw, &anchors, 400.0, 200.0).unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].translated, "+15% 暴击率");
        assert_eq!(blocks[0].x, 20.0);
        assert_eq!(blocks[0].y, 40.0);
        assert_eq!(blocks[0].width, 140.0);
        assert_eq!(blocks[0].height, 16.0);
    }

    #[test]
    fn parser_supports_pure_vision_normalized_boxes_without_ocr_anchors() {
        let raw = r#"{"blocks":[{"source":"Legendary Sword","translated":"传奇长剑","box":[100,200,500,100]}]}"#;
        let blocks = parse_translate_blocks(raw, &[], 400.0, 300.0).unwrap();
        assert_eq!(blocks.len(), 1);
        assert!((blocks[0].x - 40.0).abs() < 1e-6);
        assert!((blocks[0].y - 60.0).abs() < 1e-6);
        assert!((blocks[0].width - 200.0).abs() < 1e-6);
        assert!((blocks[0].height - 30.0).abs() < 1e-6);
    }

    #[test]
    fn parser_rejects_malformed_text_and_clamps_out_of_bounds_boxes() {
        assert!(parse_translate_blocks("sorry I cannot process", &[], 300.0, 200.0).is_err());

        let empty = parse_translate_blocks(r#"{"blocks":[]}"#, &[], 300.0, 200.0).unwrap();
        assert!(empty.is_empty());

        // 模型误返回 [x1, y1, x2, y2] (600 + 900 > 1030) 时自动折算为宽高且不越界
        let xyxy = r#"{"blocks":[{"source":"Attack","translated":"攻击力","box":[600,700,900,850]}]}"#;
        let blocks = parse_translate_blocks(xyxy, &[], 500.0, 400.0).unwrap();
        assert_eq!(blocks.len(), 1);
        assert!((blocks[0].x - 300.0).abs() < 1e-6);
        assert!((blocks[0].width - 150.0).abs() < 1e-6);
        assert!(blocks[0].x + blocks[0].width <= 500.0);
    }
}
