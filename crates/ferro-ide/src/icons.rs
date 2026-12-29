use crate::theme_ui::UiPalette;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Check,
    Bolt,
    Usb,
    Folder,
    File,
    FilePlus,
    Save,
    Refresh,
    Package,
    Wrench,
    Puzzle,
    Server,
    Settings,
    Terminal,
    Console,
    Wave,
    Warning,
    Chip,
    List,
    Search,
    Play,
    Stop,
    Reset,
    Trash,
    Send,
    Sparkle,
    Download,
    Copy,
    Expand,
    Collapse,
    Close,
    Back,
    Snippets,
    Plus,
    Minus,
}

/// Custom vector brand logo for FerroIDE (replaces missing-glyph Unicode characters on Windows).
pub fn brand_logo(ui: &mut Ui, palette: &UiPalette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same(6),
            palette.accent.gamma_multiply(0.20),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.2_f32, palette.accent),
            egui::StrokeKind::Inside,
        );
        paint_icon(painter, rect.shrink(5.5), Icon::Bolt, palette.accent);
    }
    resp.on_hover_text("FerroIDE — Fast Rust & C++ Embedded Studio")
}

/// Crisp icon-only toolbar/action button with hover highlight and tooltip (zero text clutter).
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    palette: &UiPalette,
    active: bool,
    enabled: bool,
    accent_tint: Option<Color32>,
    tooltip: &str,
) -> Response {
    icon_button_sized(ui, icon, 30.0, palette, active, enabled, accent_tint, tooltip)
}

pub fn icon_button_sized(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    palette: &UiPalette,
    active: bool,
    enabled: bool,
    accent_tint: Option<Color32>,
    tooltip: &str,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), sense);

    if ui.is_rect_visible(rect) {
        let hovered = enabled && resp.hovered();
        let bg = if active {
            palette.accent.gamma_multiply(0.22)
        } else if hovered {
            palette.border.gamma_multiply(0.55)
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), bg);
        }
        if active {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, palette.accent.gamma_multiply(0.65)),
                egui::StrokeKind::Inside,
            );
        }

        let fg = if !enabled {
            palette.text_muted.gamma_multiply(0.45)
        } else if let Some(c) = accent_tint {
            c
        } else if active || hovered {
            palette.text_primary
        } else {
            palette.text_primary.gamma_multiply(0.82)
        };

        paint_icon(ui.painter(), rect.shrink(size * 0.24), icon, fg);
    }

    resp.on_hover_text(tooltip)
}

/// Modern left Activity Rail icon button (like Zed / VS Code / Fleet) with left accent pill and optional count badge.
pub fn rail_button(
    ui: &mut Ui,
    icon: Icon,
    active: bool,
    badge: Option<usize>,
    palette: &UiPalette,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 40.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        if active {
            ui.painter().rect_filled(
                rect.shrink2(Vec2::new(4.0, 2.0)),
                CornerRadius::same(8),
                palette.accent.gamma_multiply(0.16),
            );
            // Left accent indicator bar
            let bar = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.top() + 8.0),
                Pos2::new(rect.left() + 3.5, rect.bottom() - 8.0),
            );
            ui.painter()
                .rect_filled(bar, CornerRadius::same(2), palette.accent);
        } else if hovered {
            ui.painter().rect_filled(
                rect.shrink2(Vec2::new(4.0, 2.0)),
                CornerRadius::same(8),
                palette.border.gamma_multiply(0.4),
            );
        }

        let fg = if active {
            palette.accent
        } else if hovered {
            palette.text_primary
        } else {
            palette.text_muted
        };
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
        paint_icon(ui.painter(), icon_rect, icon, fg);

        if let Some(count) = badge.filter(|&c| c > 0) {
            let badge_center = Pos2::new(rect.right() - 10.0, rect.top() + 10.0);
            ui.painter().circle_filled(badge_center, 7.0, palette.accent);
            ui.painter().text(
                badge_center,
                egui::Align2::CENTER_CENTER,
                if count > 9 { "9+".into() } else { count.to_string() },
                FontId::proportional(9.5),
                Color32::from_rgb(16, 18, 22),
            );
        }
    }

    resp.on_hover_text(tooltip)
}

/// Smooth modern pill ToggleSwitch (inspired by `dpxrs-ws`).
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, accent: Color32, border: Color32) -> Response {
    let desired = Vec2::new(38.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
        let radius = rect.height() * 0.5;
        let bg = if *on {
            accent
        } else {
            border.gamma_multiply(0.85)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius as u8), bg);
        let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        ui.painter().circle_filled(
            Pos2::new(knob_x, rect.center().y),
            radius - 2.5,
            Color32::WHITE,
        );
    }
    resp
}

/// Vector icon painter using `egui::Painter` — crisp at any DPI and zero missing-glyph emoji boxes on Windows.
pub fn paint_icon(painter: &egui::Painter, r: Rect, icon: Icon, color: Color32) {
    let w = r.width();
    let h = r.height();
    let p = |nx: f32, ny: f32| Pos2::new(r.left() + nx * w, r.top() + ny * h);
    let stroke = Stroke::new((w * 0.11).clamp(1.3, 2.2), color);
    let thin = Stroke::new((w * 0.09).clamp(1.1, 1.8), color);

    match icon {
        Icon::Check => {
            painter.add(egui::Shape::line(
                vec![p(0.16, 0.54), p(0.42, 0.78), p(0.86, 0.24)],
                stroke,
            ));
        }
        Icon::Bolt => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(0.58, 0.08),
                    p(0.22, 0.56),
                    p(0.48, 0.56),
                    p(0.40, 0.92),
                    p(0.78, 0.44),
                    p(0.52, 0.44),
                ],
                stroke,
            ));
        }
        Icon::Usb => {
            painter.line_segment([p(0.5, 0.88), p(0.5, 0.16)], stroke);
            painter.line_segment([p(0.5, 0.14), p(0.36, 0.28)], stroke);
            painter.line_segment([p(0.5, 0.14), p(0.64, 0.28)], stroke);
            painter.line_segment([p(0.5, 0.66), p(0.24, 0.48)], thin);
            painter.line_segment([p(0.24, 0.48), p(0.24, 0.34)], thin);
            painter.circle_filled(p(0.24, 0.32), w * 0.09, color);
            painter.line_segment([p(0.5, 0.58), p(0.76, 0.42)], thin);
            painter.rect_filled(
                Rect::from_center_size(p(0.76, 0.38), Vec2::splat(w * 0.16)),
                1.0,
                color,
            );
            painter.circle_filled(p(0.5, 0.86), w * 0.11, color);
        }
        Icon::Folder => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(0.10, 0.24),
                    p(0.42, 0.24),
                    p(0.52, 0.34),
                    p(0.90, 0.34),
                    p(0.90, 0.82),
                    p(0.10, 0.82),
                ],
                stroke,
            ));
        }
        Icon::File => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(0.22, 0.10),
                    p(0.60, 0.10),
                    p(0.80, 0.30),
                    p(0.80, 0.90),
                    p(0.22, 0.90),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![p(0.60, 0.10), p(0.60, 0.30), p(0.80, 0.30)],
                thin,
            ));
        }
        Icon::FilePlus => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(0.20, 0.10),
                    p(0.60, 0.10),
                    p(0.80, 0.30),
                    p(0.80, 0.90),
                    p(0.20, 0.90),
                ],
                stroke,
            ));
            painter.line_segment([p(0.50, 0.44), p(0.50, 0.74)], stroke);
            painter.line_segment([p(0.35, 0.59), p(0.65, 0.59)], stroke);
        }
        Icon::Save => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(0.14, 0.14),
                    p(0.74, 0.14),
                    p(0.86, 0.26),
                    p(0.86, 0.86),
                    p(0.14, 0.86),
                ],
                stroke,
            ));
            painter.rect_stroke(
                Rect::from_min_max(p(0.28, 0.14), p(0.66, 0.40)),
                1.0,
                thin,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.26, 0.56), p(0.74, 0.86)),
                1.0,
                thin,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Refresh => {
            let c = r.center();
            let rad = w * 0.36;
            let mut pts = Vec::new();
            for i in 0..=14 {
                let a = -0.3 + (i as f32 / 14.0) * std::f32::consts::PI * 1.65;
                pts.push(Pos2::new(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            painter.add(egui::Shape::line(pts, stroke));
            painter.line_segment([p(0.82, 0.18), p(0.84, 0.40)], stroke);
            painter.line_segment([p(0.62, 0.38), p(0.84, 0.40)], stroke);
        }
        Icon::Package => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(0.50, 0.10),
                    p(0.86, 0.28),
                    p(0.86, 0.72),
                    p(0.50, 0.90),
                    p(0.14, 0.72),
                    p(0.14, 0.28),
                ],
                stroke,
            ));
            painter.line_segment([p(0.14, 0.28), p(0.50, 0.46)], thin);
            painter.line_segment([p(0.86, 0.28), p(0.50, 0.46)], thin);
            painter.line_segment([p(0.50, 0.46), p(0.50, 0.90)], thin);
        }
        Icon::Wrench => {
            painter.line_segment([p(0.22, 0.78), p(0.62, 0.38)], stroke);
            painter.circle_stroke(p(0.70, 0.30), w * 0.18, stroke);
            painter.circle_filled(p(0.22, 0.78), w * 0.08, color);
        }
        Icon::Puzzle => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.18, 0.24), p(0.78, 0.84)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(p(0.48, 0.20), w * 0.10, color);
            painter.circle_filled(p(0.82, 0.54), w * 0.10, color);
        }
        Icon::Server => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.16), p(0.86, 0.46)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.54), p(0.86, 0.84)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(p(0.28, 0.31), w * 0.06, color);
            painter.circle_filled(p(0.28, 0.69), w * 0.06, color);
        }
        Icon::Settings => {
            let c = r.center();
            painter.circle_stroke(c, w * 0.17, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p1 = Pos2::new(c.x + a.cos() * w * 0.28, c.y + a.sin() * w * 0.28);
                let p2 = Pos2::new(c.x + a.cos() * w * 0.42, c.y + a.sin() * w * 0.42);
                painter.line_segment([p1, p2], stroke);
            }
        }
        Icon::Terminal => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.10, 0.16), p(0.90, 0.84)),
                2.0,
                thin,
                egui::StrokeKind::Inside,
            );
            painter.add(egui::Shape::line(
                vec![p(0.26, 0.36), p(0.44, 0.50), p(0.26, 0.64)],
                stroke,
            ));
            painter.line_segment([p(0.52, 0.64), p(0.74, 0.64)], stroke);
        }
        Icon::Console => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.10, 0.16), p(0.90, 0.84)),
                2.0,
                thin,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.22, 0.36), p(0.78, 0.36)], thin);
            painter.line_segment([p(0.22, 0.52), p(0.66, 0.52)], thin);
            painter.line_segment([p(0.22, 0.68), p(0.54, 0.68)], thin);
        }
        Icon::Wave => {
            painter.add(egui::Shape::line(
                vec![
                    p(0.08, 0.56),
                    p(0.26, 0.56),
                    p(0.38, 0.22),
                    p(0.56, 0.80),
                    p(0.70, 0.44),
                    p(0.92, 0.44),
                ],
                stroke,
            ));
        }
        Icon::Warning => {
            painter.add(egui::Shape::closed_line(
                vec![p(0.50, 0.12), p(0.90, 0.86), p(0.10, 0.86)],
                stroke,
            ));
            painter.line_segment([p(0.50, 0.38), p(0.50, 0.62)], stroke);
            painter.circle_filled(p(0.50, 0.74), w * 0.06, color);
        }
        Icon::Chip => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.26, 0.26), p(0.74, 0.74)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            for t in [0.36, 0.50, 0.64] {
                painter.line_segment([p(t, 0.10), p(t, 0.26)], thin);
                painter.line_segment([p(t, 0.74), p(t, 0.90)], thin);
                painter.line_segment([p(0.10, t), p(0.26, t)], thin);
                painter.line_segment([p(0.74, t), p(0.90, t)], thin);
            }
        }
        Icon::List => {
            for y in [0.26, 0.50, 0.74] {
                painter.circle_filled(p(0.20, y), w * 0.06, color);
                painter.line_segment([p(0.36, y), p(0.86, y)], stroke);
            }
        }
        Icon::Search => {
            painter.circle_stroke(p(0.44, 0.44), w * 0.26, stroke);
            painter.line_segment([p(0.64, 0.64), p(0.88, 0.88)], stroke);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.26, 0.18), p(0.82, 0.50), p(0.26, 0.82)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_min_max(p(0.22, 0.22), p(0.78, 0.78)),
                2.0,
                color,
            );
        }
        Icon::Reset => {
            painter.add(egui::Shape::line(
                vec![p(0.22, 0.44), p(0.22, 0.20), p(0.46, 0.20)],
                stroke,
            ));
            let c = r.center();
            let rad = w * 0.34;
            let mut pts = Vec::new();
            for i in 0..=12 {
                let a = -2.4 + (i as f32 / 12.0) * std::f32::consts::PI * 1.5;
                pts.push(Pos2::new(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Trash => {
            painter.line_segment([p(0.18, 0.26), p(0.82, 0.26)], stroke);
            painter.line_segment([p(0.38, 0.16), p(0.62, 0.16)], stroke);
            painter.add(egui::Shape::closed_line(
                vec![p(0.26, 0.26), p(0.74, 0.26), p(0.68, 0.86), p(0.32, 0.86)],
                thin,
            ));
        }
        Icon::Send => {
            painter.add(egui::Shape::closed_line(
                vec![p(0.14, 0.20), p(0.88, 0.50), p(0.14, 0.80), p(0.30, 0.50)],
                stroke,
            ));
        }
        Icon::Sparkle => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(0.50, 0.08),
                    p(0.60, 0.40),
                    p(0.92, 0.50),
                    p(0.60, 0.60),
                    p(0.50, 0.92),
                    p(0.40, 0.60),
                    p(0.08, 0.50),
                    p(0.40, 0.40),
                ],
                stroke,
            ));
        }
        Icon::Download => {
            painter.line_segment([p(0.50, 0.14), p(0.50, 0.66)], stroke);
            painter.add(egui::Shape::line(
                vec![p(0.30, 0.48), p(0.50, 0.68), p(0.70, 0.48)],
                stroke,
            ));
            painter.line_segment([p(0.18, 0.84), p(0.82, 0.84)], stroke);
        }
        Icon::Copy => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.32, 0.32), p(0.84, 0.84)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.add(egui::Shape::line(
                vec![p(0.66, 0.32), p(0.66, 0.16), p(0.16, 0.16), p(0.16, 0.66), p(0.32, 0.66)],
                thin,
            ));
        }
        Icon::Expand => {
            painter.add(egui::Shape::line(vec![p(0.56, 0.16), p(0.84, 0.16), p(0.84, 0.44)], stroke));
            painter.line_segment([p(0.84, 0.16), p(0.56, 0.44)], thin);
            painter.add(egui::Shape::line(vec![p(0.44, 0.84), p(0.16, 0.84), p(0.16, 0.56)], stroke));
            painter.line_segment([p(0.16, 0.84), p(0.44, 0.56)], thin);
        }
        Icon::Collapse => {
            painter.add(egui::Shape::line(vec![p(0.56, 0.44), p(0.56, 0.16)], stroke));
            painter.add(egui::Shape::line(vec![p(0.56, 0.44), p(0.84, 0.44)], stroke));
            painter.add(egui::Shape::line(vec![p(0.44, 0.56), p(0.44, 0.84)], stroke));
            painter.add(egui::Shape::line(vec![p(0.44, 0.56), p(0.16, 0.56)], stroke));
        }
        Icon::Close => {
            painter.line_segment([p(0.22, 0.22), p(0.78, 0.78)], stroke);
            painter.line_segment([p(0.78, 0.22), p(0.22, 0.78)], stroke);
        }
        Icon::Back => {
            painter.line_segment([p(0.80, 0.50), p(0.20, 0.50)], stroke);
            painter.add(egui::Shape::line(
                vec![p(0.44, 0.24), p(0.20, 0.50), p(0.44, 0.76)],
                stroke,
            ));
        }
        Icon::Snippets => {
            painter.add(egui::Shape::line(
                vec![p(0.38, 0.18), p(0.24, 0.30), p(0.24, 0.45), p(0.14, 0.50), p(0.24, 0.55), p(0.24, 0.70), p(0.38, 0.82)],
                thin,
            ));
            painter.add(egui::Shape::line(
                vec![p(0.62, 0.18), p(0.76, 0.30), p(0.76, 0.45), p(0.86, 0.50), p(0.76, 0.55), p(0.76, 0.70), p(0.62, 0.82)],
                thin,
            ));
        }
        Icon::Plus => {
            painter.line_segment([p(0.50, 0.20), p(0.50, 0.80)], stroke);
            painter.line_segment([p(0.20, 0.50), p(0.80, 0.50)], stroke);
        }
        Icon::Minus => {
            painter.line_segment([p(0.20, 0.50), p(0.80, 0.50)], stroke);
        }
    }
}
