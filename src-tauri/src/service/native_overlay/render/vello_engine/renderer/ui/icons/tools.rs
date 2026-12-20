use crate::service::native_overlay::render::toolbar::style;
use crate::service::native_overlay::render::toolbar::types::{ToolType, ToolbarButton};
use vello::kurbo::{Affine, BezPath, Cap, Circle, Join, Line, Rect, RoundedRect, Stroke};
use vello::peniko::{Brush, Color, Fill};

/// lucide 风格描边：1.5px + 圆端帽/圆转角（设计基准 docs/design §C）
fn lucide_stroke() -> Stroke {
    Stroke::new(style::ICON_STROKE_VELLO)
        .with_caps(Cap::Round)
        .with_join(Join::Round)
}

fn icon_brush(tool: &ToolType, is_active: bool) -> Brush {
    if is_active {
        Brush::Solid(Color::WHITE)
    } else if *tool == ToolType::Cancel {
        Brush::Solid(style::rgba_to_vello(style::COLOR_BAD))
    } else {
        Brush::Solid(style::rgba_to_vello(style::COLOR_ICON_MUTED))
    }
}

pub fn draw_tool_icon(scene: &mut vello::Scene, btn: &ToolbarButton, is_active: bool) {
    let rect = Rect::new(
        btn.rect.left as f64,
        btn.rect.top as f64,
        btn.rect.right as f64,
        btn.rect.bottom as f64,
    );
    let cx = rect.center().x;
    let cy = rect.center().y;
    let sc = style::ICON_SCALE_VELLO;

    // 选中态按钮底为 accent 填充，图标恒为白（on-accent）
    let brush = icon_brush(&btn.tool, is_active);
    let stroke = lucide_stroke();
    let xf = Affine::translate((cx, cy)) * Affine::scale(sc);

    match btn.tool {
        // square
        ToolType::Rect => {
            let r = RoundedRect::new(-6.0, -6.0, 6.0, 6.0, 1.5);
            scene.stroke(&stroke, xf, &brush, None, &r);
        }
        // circle
        ToolType::Ellipse => {
            let circle = Circle::new((0.0, 0.0), 6.5);
            scene.stroke(&stroke, xf, &brush, None, &circle);
        }
        // minus（水平短线）
        ToolType::Line => {
            let line = Line::new((-6.0, 0.0), (6.0, 0.0));
            scene.stroke(&stroke, xf, &brush, None, &line);
        }
        // move-up-right（对角线 + 右上箭头头部）
        ToolType::Arrow => {
            let mut path = BezPath::new();
            path.move_to((-5.5, 5.5));
            path.line_to((5.5, -5.5));
            path.move_to((-0.5, -5.5));
            path.line_to((5.5, -5.5));
            path.line_to((5.5, 0.5));
            scene.stroke(&stroke, xf, &brush, None, &path);
        }
        // pen-line（斜置钢笔 + 底部短横线）
        ToolType::Brush => {
            // 笔身
            let body = Line::new((-6.0, 5.4), (2.6, -3.2));
            scene.stroke(&stroke, xf, &brush, None, &body);
            // 笔头（旋转小方块）
            let mut nib = BezPath::new();
            nib.move_to((2.6, -3.2));
            nib.line_to((4.7, -5.3));
            nib.line_to((6.1, -3.9));
            nib.line_to((4.0, -1.8));
            nib.close_path();
            scene.stroke(&stroke, xf, &brush, None, &nib);
            // 底部 line
            let base = Line::new((0.5, 6.5), (6.5, 6.5));
            scene.stroke(&stroke, xf, &brush, None, &base);
        }
        // type（衬线 T）
        ToolType::Text => {
            let mut path = BezPath::new();
            path.move_to((-6.0, -3.2));
            path.line_to((-6.0, -5.8));
            path.line_to((6.0, -5.8));
            path.line_to((6.0, -3.2));
            path.move_to((0.0, -5.8));
            path.line_to((0.0, 5.8));
            path.move_to((-2.6, 5.8));
            path.line_to((2.6, 5.8));
            scene.stroke(&stroke, xf, &brush, None, &path);
        }
        // grid-3x3
        ToolType::Mosaic => {
            let r = RoundedRect::new(-6.0, -6.0, 6.0, 6.0, 1.5);
            scene.stroke(&stroke, xf, &brush, None, &r);
            let mut lines = BezPath::new();
            lines.move_to((-2.0, -6.0));
            lines.line_to((-2.0, 6.0));
            lines.move_to((2.0, -6.0));
            lines.line_to((2.0, 6.0));
            lines.move_to((-6.0, -2.0));
            lines.line_to((6.0, -2.0));
            lines.move_to((-6.0, 2.0));
            lines.line_to((6.0, 2.0));
            scene.stroke(
                &Stroke::new(style::ICON_DETAIL_STROKE_VELLO - 0.1).with_caps(Cap::Round),
                xf,
                &brush,
                None,
                &lines,
            );
        }
        // hash（#）
        ToolType::Number => {
            let mut path = BezPath::new();
            path.move_to((-6.0, -2.3));
            path.line_to((6.0, -2.3));
            path.move_to((-6.0, 2.3));
            path.line_to((6.0, 2.3));
            path.move_to((-1.3, -6.2));
            path.line_to((-2.6, 6.2));
            path.move_to((2.6, -6.2));
            path.line_to((1.3, 6.2));
            scene.stroke(&stroke, xf, &brush, None, &path);
        }
        // scan-text（四角括号 + 文本行）
        ToolType::Ocr => {
            let mut corners = BezPath::new();
            corners.move_to((-6.5, -3.5));
            corners.line_to((-6.5, -6.5));
            corners.line_to((-3.5, -6.5));
            corners.move_to((3.5, -6.5));
            corners.line_to((6.5, -6.5));
            corners.line_to((6.5, -3.5));
            corners.move_to((-6.5, 3.5));
            corners.line_to((-6.5, 6.5));
            corners.line_to((-3.5, 6.5));
            corners.move_to((6.5, 3.5));
            corners.line_to((6.5, 6.5));
            corners.line_to((3.5, 6.5));
            scene.stroke(&stroke, xf, &brush, None, &corners);
            let mut lines = BezPath::new();
            lines.move_to((-3.0, -1.8));
            lines.line_to((3.0, -1.8));
            lines.move_to((-3.0, 1.8));
            lines.line_to((1.5, 1.8));
            scene.stroke(
                &Stroke::new(style::ICON_DETAIL_STROKE_VELLO).with_caps(Cap::Round),
                xf,
                &brush,
                None,
                &lines,
            );
        }
        // 原位翻译（lucide languages：左上“文”字骨架 + 右下“A”字骨架）
        ToolType::Translate => {
            let mut path = BezPath::new();
            // 左上横与短竖 + 撇捺
            path.move_to((-6.5, -3.8));
            path.line_to((0.5, -3.8));
            path.move_to((-3.0, -6.2));
            path.line_to((-3.0, -3.8));
            path.move_to((-1.2, -3.8));
            path.quad_to((-2.2, 0.2), (-6.0, 2.2));
            path.move_to((-4.6, -1.6));
            path.quad_to((-2.8, 0.6), (-0.4, 2.0));
            // 右下 A 字
            path.move_to((0.6, 6.2));
            path.line_to((3.4, -0.6));
            path.line_to((6.2, 6.2));
            path.move_to((1.6, 4.0));
            path.line_to((5.2, 4.0));
            scene.stroke(&stroke, xf, &brush, None, &path);
        }
        // AI 识图问答（lucide sparkles：四角主星 + 右上微星）
        ToolType::AiAsk => {
            let mut star = BezPath::new();
            star.move_to((-1.2, -6.2));
            star.quad_to((-1.2, -1.2), (-6.2, -1.2));
            star.quad_to((-1.2, -1.2), (-1.2, 3.8));
            star.quad_to((-1.2, -1.2), (3.8, -1.2));
            star.quad_to((-1.2, -1.2), (-1.2, -6.2));
            star.close_path();
            scene.stroke(&stroke, xf, &brush, None, &star);

            let mut mini = BezPath::new();
            mini.move_to((4.6, 1.8));
            mini.line_to((4.6, 6.2));
            mini.move_to((2.4, 4.0));
            mini.line_to((6.8, 4.0));
            scene.stroke(&stroke, xf, &brush, None, &mini);
        }
        // 滚动长截图（顶部面板 + 向下箭头）
        ToolType::Scrolling => {
            let panel = RoundedRect::new(-6.0, -6.5, 6.0, -1.5, 1.2);
            scene.stroke(&stroke, xf, &brush, None, &panel);
            let mut arrow = BezPath::new();
            arrow.move_to((0.0, 0.8));
            arrow.line_to((0.0, 5.8));
            arrow.move_to((-2.8, 3.2));
            arrow.line_to((0.0, 6.0));
            arrow.line_to((2.8, 3.2));
            scene.stroke(&stroke, xf, &brush, None, &arrow);
        }
        _ => {
            // 兜底：小圆点占位（不应到达）
            scene.fill(
                Fill::NonZero,
                xf,
                &brush,
                None,
                &Circle::new((0.0, 0.0), 2.0),
            );
        }
    }
}
