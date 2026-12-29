use crate::theme_ui::UiPalette;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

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

/// Clean geometric brand logo for FerroIDE.
pub fn brand_logo(ui: &mut Ui, palette: &UiPalette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same(6),
            palette.accent.gamma_multiply(0.16),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.4_f32, palette.accent),
            egui::StrokeKind::Inside,
        );
        paint_icon(painter, rect.shrink(5.5), Icon::Bolt, palette.accent);
    }
    resp.on_hover_text("FerroIDE — Fast Rust & C++ Embedded Studio")
}

/// Crisp icon-only toolbar/action button with hover highlight and tooltip.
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
            palette.accent.gamma_multiply(0.20)
        } else if hovered {
            palette.border.gamma_multiply(0.50)
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
        }
        if active {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, palette.accent.gamma_multiply(0.60)),
                egui::StrokeKind::Inside,
            );
        }

        let fg = if !enabled {
            palette.text_muted.gamma_multiply(0.42)
        } else if let Some(c) = accent_tint {
            c
        } else if active || hovered {
            palette.text_primary
        } else {
            palette.text_primary.gamma_multiply(0.84)
        };

        paint_icon(ui.painter(), rect.shrink(size * 0.23), icon, fg);
    }

    resp.on_hover_text(tooltip)
}

/// Modern left Activity Rail icon button with left accent pill and optional count badge.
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
                palette.accent.gamma_multiply(0.15),
            );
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
                palette.border.gamma_multiply(0.38),
            );
        }

        let fg = if active {
            palette.accent
        } else if hovered {
            palette.text_primary
        } else {
            palette.text_muted
        };
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(17.0));
        paint_icon(ui.painter(), icon_rect, icon, fg);

        if let Some(count) = badge.filter(|&c| c > 0) {
            let badge_center = Pos2::new(rect.right() - 10.0, rect.top() + 10.0);
            ui.painter().circle_filled(badge_center, 7.0, palette.accent);
            ui.painter().text(
                badge_center,
                egui::Align2::CENTER_CENTER,
                if count > 9 {
                    "9+".into()
                } else {
                    count.to_string()
                },
                FontId::proportional(9.5),
                Color32::from_rgb(16, 18, 22),
            );
        }
    }

    resp.on_hover_text(tooltip)
}

/// Smooth modern pill ToggleSwitch.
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

// ============================================================================
// Clean Uniform-Stroke Geometric Icon Engine
// Single consistent 1.5px stroke weight, soft rounded corners, zero clutter
// ============================================================================

/// Smoothly fillets corners of a polygon/polyline with quadratic curves.
fn rounded_path(pts: &[Pos2], radius: f32, closed: bool) -> Vec<Pos2> {
    let n = pts.len();
    if n < 3 || radius <= 0.01 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n * 4);
    let steps = 3usize;

    for i in 0..n {
        if !closed && (i == 0 || i == n - 1) {
            out.push(pts[i]);
            continue;
        }
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];

        let v1 = prev - curr;
        let v2 = next - curr;
        let len1 = v1.length();
        let len2 = v2.length();
        if len1 < 1e-4 || len2 < 1e-4 {
            out.push(curr);
            continue;
        }

        let r = radius.min(len1 * 0.42).min(len2 * 0.42);
        let a = curr + v1 * (r / len1);
        let b = curr + v2 * (r / len2);

        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let u = 1.0 - t;
            out.push(Pos2::new(
                u * u * a.x + 2.0 * u * t * curr.x + t * t * b.x,
                u * u * a.y + 2.0 * u * t * curr.y + t * t * b.y,
            ));
        }
    }
    out
}

fn arc_points(center: Pos2, radius: f32, start_rad: f32, end_rad: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start_rad + (end_rad - start_rad) * t;
            Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect()
}

fn quad_curve(p0: Pos2, p1: Pos2, p2: Pos2, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            Pos2::new(
                u * u * p0.x + 2.0 * u * t * p1.x + t * t * p2.x,
                u * u * p0.y + 2.0 * u * t * p1.y + t * t * p2.y,
            )
        })
        .collect()
}

/// Crisp, minimal, uniform-stroke vector icon painter.
/// Every icon uses the exact same stroke weight, corner softness, and clean silhouette.
pub fn paint_icon(painter: &egui::Painter, r: Rect, icon: Icon, color: Color32) {
    let w = r.width();
    let h = r.height();
    let p = |nx: f32, ny: f32| Pos2::new(r.left() + nx * w, r.top() + ny * h);

    // One uniform stroke across every icon (matches 1.5–1.6px on 16–18px icons)
    let sw = (w * 0.092).clamp(1.35, 1.65);
    let s = Stroke::new(sw, color);
    let cr = CornerRadius::same((w * 0.13).clamp(2.0, 3.0) as u8);
    let rad = w * 0.09;

    match icon {
        Icon::Check => {
            let pts = rounded_path(&[p(0.15, 0.54), p(0.40, 0.78), p(0.86, 0.24)], rad, false);
            painter.add(egui::Shape::line(pts, s));
        }

        Icon::Bolt => {
            let pts = rounded_path(
                &[
                    p(0.57, 0.08),
                    p(0.22, 0.55),
                    p(0.49, 0.55),
                    p(0.43, 0.92),
                    p(0.78, 0.45),
                    p(0.51, 0.45),
                ],
                w * 0.05,
                true,
            );
            painter.add(egui::Shape::closed_line(pts, s));
        }

        Icon::Usb => {
            // Simple, unmistakable USB fork
            painter.line_segment([p(0.50, 0.84), p(0.50, 0.14)], s);
            painter.add(egui::Shape::line(
                vec![p(0.36, 0.28), p(0.50, 0.14), p(0.64, 0.28)],
                s,
            ));
            painter.add(egui::Shape::line(
                rounded_path(&[p(0.50, 0.66), p(0.22, 0.50), p(0.22, 0.36)], rad, false),
                s,
            ));
            painter.circle_filled(p(0.22, 0.33), sw * 0.95, color);
            painter.add(egui::Shape::line(
                rounded_path(&[p(0.50, 0.58), p(0.78, 0.42), p(0.78, 0.34)], rad, false),
                s,
            ));
            painter.rect_filled(
                Rect::from_center_size(p(0.78, 0.31), Vec2::splat(sw * 1.8)),
                CornerRadius::same(1),
                color,
            );
            painter.circle_filled(p(0.50, 0.85), sw * 1.05, color);
        }

        Icon::Folder => {
            let pts = rounded_path(
                &[
                    p(0.10, 0.22),
                    p(0.40, 0.22),
                    p(0.50, 0.33),
                    p(0.90, 0.33),
                    p(0.90, 0.84),
                    p(0.10, 0.84),
                ],
                rad,
                true,
            );
            painter.add(egui::Shape::closed_line(pts, s));
        }

        Icon::File => {
            let pts = rounded_path(
                &[
                    p(0.20, 0.10),
                    p(0.58, 0.10),
                    p(0.80, 0.32),
                    p(0.80, 0.90),
                    p(0.20, 0.90),
                ],
                rad,
                true,
            );
            painter.add(egui::Shape::closed_line(pts, s));
            painter.add(egui::Shape::line(
                vec![p(0.58, 0.10), p(0.58, 0.32), p(0.80, 0.32)],
                s,
            ));
        }

        Icon::FilePlus => {
            let pts = rounded_path(
                &[
                    p(0.20, 0.10),
                    p(0.58, 0.10),
                    p(0.80, 0.32),
                    p(0.80, 0.90),
                    p(0.20, 0.90),
                ],
                rad,
                true,
            );
            painter.add(egui::Shape::closed_line(pts, s));
            painter.line_segment([p(0.50, 0.44), p(0.50, 0.74)], s);
            painter.line_segment([p(0.35, 0.59), p(0.65, 0.59)], s);
        }

        Icon::Save => {
            // Clean floppy disk (Figma 01/19 proportions, uniform stroke)
            let pts = rounded_path(
                &[
                    p(0.13, 0.13),
                    p(0.71, 0.13),
                    p(0.87, 0.29),
                    p(0.87, 0.87),
                    p(0.13, 0.87),
                ],
                rad,
                true,
            );
            painter.add(egui::Shape::closed_line(pts, s));
            painter.add(egui::Shape::line(
                vec![p(0.30, 0.13), p(0.30, 0.38), p(0.64, 0.38), p(0.64, 0.13)],
                s,
            ));
            painter.add(egui::Shape::line(
                vec![p(0.28, 0.87), p(0.28, 0.58), p(0.72, 0.58), p(0.72, 0.87)],
                s,
            ));
        }

        Icon::Refresh => {
            let c = r.center();
            let pts = arc_points(c, w * 0.36, -0.60, 4.30, 22);
            let tip = pts[0];
            painter.add(egui::Shape::line(pts, s));
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(tip.x, tip.y - w * 0.18),
                    tip,
                    Pos2::new(tip.x - w * 0.18, tip.y),
                ],
                s,
            ));
        }

        Icon::Package => {
            let hex = rounded_path(
                &[
                    p(0.50, 0.10),
                    p(0.86, 0.29),
                    p(0.86, 0.71),
                    p(0.50, 0.90),
                    p(0.14, 0.71),
                    p(0.14, 0.29),
                ],
                w * 0.06,
                true,
            );
            painter.add(egui::Shape::closed_line(hex, s));
            painter.line_segment([p(0.14, 0.29), p(0.50, 0.49)], s);
            painter.line_segment([p(0.86, 0.29), p(0.50, 0.49)], s);
            painter.line_segment([p(0.50, 0.49), p(0.50, 0.90)], s);
        }

        Icon::Wrench => {
            // Simple clean wrench: open jaw arc + straight handle
            let jaw_c = p(0.68, 0.32);
            let jaw = arc_points(jaw_c, w * 0.21, 0.15, TAU - 1.35, 16);
            painter.add(egui::Shape::line(jaw, s));
            painter.line_segment([p(0.53, 0.47), p(0.18, 0.82)], s);
        }

        Icon::Puzzle => {
            // Clean 4-module extension grid (Figma 08 / modern IDE style — crystal clear at 16px!)
            let g_cr = CornerRadius::same((w * 0.09).clamp(1.5, 2.5) as u8);
            painter.rect_stroke(Rect::from_min_max(p(0.12, 0.12), p(0.45, 0.45)), g_cr, s, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_max(p(0.12, 0.55), p(0.45, 0.88)), g_cr, s, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_max(p(0.55, 0.55), p(0.88, 0.88)), g_cr, s, egui::StrokeKind::Middle);
            // Top-right detached/active extension module
            painter.rect_stroke(Rect::from_min_max(p(0.60, 0.08), p(0.92, 0.40)), g_cr, s, egui::StrokeKind::Middle);
        }

        Icon::Server => {
            painter.rect_stroke(Rect::from_min_max(p(0.12, 0.16), p(0.88, 0.45)), cr, s, egui::StrokeKind::Middle);
            painter.rect_stroke(Rect::from_min_max(p(0.12, 0.55), p(0.88, 0.84)), cr, s, egui::StrokeKind::Middle);
            painter.circle_filled(p(0.28, 0.305), sw * 0.7, color);
            painter.circle_filled(p(0.28, 0.695), sw * 0.7, color);
        }

        Icon::Settings => {
            // Smooth 6-tooth gear (Figma 01/19 style) + clean center ring
            let c = r.center();
            let r_out = w * 0.43;
            let r_in = w * 0.31;
            let mut raw = Vec::with_capacity(24);
            for i in 0..6 {
                let base = -FRAC_PI_2 + (i as f32) * (TAU / 6.0);
                let step = TAU / 24.0;
                raw.push(Pos2::new(c.x + (base - step * 0.85).cos() * r_out, c.y + (base - step * 0.85).sin() * r_out));
                raw.push(Pos2::new(c.x + (base + step * 0.85).cos() * r_out, c.y + (base + step * 0.85).sin() * r_out));
                raw.push(Pos2::new(c.x + (base + step * 1.45).cos() * r_in, c.y + (base + step * 1.45).sin() * r_in));
                raw.push(Pos2::new(c.x + (base + step * 2.55).cos() * r_in, c.y + (base + step * 2.55).sin() * r_in));
            }
            let gear = rounded_path(&raw, w * 0.04, true);
            painter.add(egui::Shape::closed_line(gear, s));
            painter.circle_stroke(c, w * 0.145, s);
        }

        Icon::Terminal => {
            painter.rect_stroke(Rect::from_min_max(p(0.10, 0.16), p(0.90, 0.84)), cr, s, egui::StrokeKind::Middle);
            painter.add(egui::Shape::line(
                vec![p(0.26, 0.38), p(0.42, 0.51), p(0.26, 0.64)],
                s,
            ));
            painter.line_segment([p(0.50, 0.64), p(0.74, 0.64)], s);
        }

        Icon::Console => {
            // Simple clean monitor window with header line (Figma 17 panel style)
            painter.rect_stroke(Rect::from_min_max(p(0.10, 0.16), p(0.90, 0.84)), cr, s, egui::StrokeKind::Middle);
            painter.line_segment([p(0.10, 0.36), p(0.90, 0.36)], s);
            painter.line_segment([p(0.25, 0.56), p(0.72, 0.56)], s);
        }

        Icon::Wave => {
            // Clean ECG / Plotter wave (Figma 06 style)
            painter.add(egui::Shape::line(
                vec![
                    p(0.08, 0.54),
                    p(0.28, 0.54),
                    p(0.40, 0.20),
                    p(0.58, 0.80),
                    p(0.70, 0.46),
                    p(0.92, 0.46),
                ],
                s,
            ));
        }

        Icon::Warning => {
            let tri = rounded_path(&[p(0.50, 0.12), p(0.90, 0.86), p(0.10, 0.86)], rad, true);
            painter.add(egui::Shape::closed_line(tri, s));
            painter.line_segment([p(0.50, 0.40), p(0.50, 0.61)], s);
            painter.circle_filled(p(0.50, 0.74), sw * 0.65, color);
        }

        Icon::Chip => {
            // Clean MCU chip: rounded body + 2 crisp pins per side (never muddies at 16px!)
            painter.rect_stroke(Rect::from_min_max(p(0.26, 0.26), p(0.74, 0.74)), cr, s, egui::StrokeKind::Middle);
            for t in [0.39, 0.61] {
                painter.line_segment([p(t, 0.10), p(t, 0.26)], s);
                painter.line_segment([p(t, 0.74), p(t, 0.90)], s);
                painter.line_segment([p(0.10, t), p(0.26, t)], s);
                painter.line_segment([p(0.74, t), p(0.90, t)], s);
            }
        }

        Icon::List => {
            for y in [0.24, 0.50, 0.76] {
                painter.circle_filled(p(0.16, y), sw * 0.65, color);
                painter.line_segment([p(0.34, y), p(0.88, y)], s);
            }
        }

        Icon::Search => {
            painter.circle_stroke(p(0.44, 0.44), w * 0.28, s);
            painter.line_segment([p(0.65, 0.65), p(0.88, 0.88)], s);
        }

        Icon::Play => {
            let pts = rounded_path(&[p(0.26, 0.18), p(0.82, 0.50), p(0.26, 0.82)], w * 0.06, true);
            painter.add(egui::Shape::closed_line(pts, s));
        }

        Icon::Stop => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.20, 0.20), p(0.80, 0.80)),
                cr,
                s,
                egui::StrokeKind::Middle,
            );
        }

        Icon::Reset => {
            // Clean undo / reset arrow (Figma 01/19)
            painter.add(egui::Shape::line(
                vec![p(0.38, 0.18), p(0.16, 0.38), p(0.38, 0.58)],
                s,
            ));
            let mut path = vec![p(0.18, 0.38), p(0.62, 0.38)];
            path.extend(arc_points(p(0.62, 0.61), w * 0.23, -FRAC_PI_2, FRAC_PI_2, 12));
            path.push(p(0.38, 0.84));
            painter.add(egui::Shape::line(path, s));
        }

        Icon::Trash => {
            // Clean simple trash bin (Figma 01/19)
            painter.line_segment([p(0.14, 0.26), p(0.86, 0.26)], s);
            painter.add(egui::Shape::line(
                vec![p(0.36, 0.26), p(0.36, 0.14), p(0.64, 0.14), p(0.64, 0.26)],
                s,
            ));
            let body = rounded_path(
                &[p(0.24, 0.26), p(0.30, 0.86), p(0.70, 0.86), p(0.76, 0.26)],
                w * 0.06,
                false,
            );
            painter.add(egui::Shape::line(body, s));
        }

        Icon::Send => {
            let pts = rounded_path(
                &[p(0.12, 0.20), p(0.88, 0.50), p(0.12, 0.80), p(0.28, 0.50)],
                w * 0.05,
                true,
            );
            painter.add(egui::Shape::closed_line(pts, s));
        }

        Icon::Sparkle => {
            // Clean single 4-point star (4 open concave curves, zero clutter)
            let top = p(0.50, 0.10);
            let right = p(0.90, 0.50);
            let bottom = p(0.50, 0.90);
            let left = p(0.10, 0.50);
            let ctrl = p(0.50, 0.50);
            for (a, b) in [(top, right), (right, bottom), (bottom, left), (left, top)] {
                painter.add(egui::Shape::line(quad_curve(a, ctrl, b, 8), s));
            }
        }

        Icon::Download => {
            // Clean tray-download (Figma 18)
            painter.line_segment([p(0.50, 0.14), p(0.50, 0.64)], s);
            painter.add(egui::Shape::line(
                vec![p(0.30, 0.45), p(0.50, 0.65), p(0.70, 0.45)],
                s,
            ));
            let tray = rounded_path(
                &[p(0.14, 0.68), p(0.14, 0.86), p(0.86, 0.86), p(0.86, 0.68)],
                rad,
                false,
            );
            painter.add(egui::Shape::line(tray, s));
        }

        Icon::Copy => {
            // Clean layered squares (Figma 01/02/21)
            painter.rect_stroke(Rect::from_min_max(p(0.36, 0.36), p(0.88, 0.88)), cr, s, egui::StrokeKind::Middle);
            let back = rounded_path(
                &[p(0.64, 0.24), p(0.64, 0.12), p(0.12, 0.12), p(0.12, 0.64), p(0.24, 0.64)],
                rad,
                false,
            );
            painter.add(egui::Shape::line(back, s));
        }

        Icon::Expand => {
            painter.add(egui::Shape::line(vec![p(0.56, 0.14), p(0.86, 0.14), p(0.86, 0.44)], s));
            painter.line_segment([p(0.86, 0.14), p(0.56, 0.44)], s);
            painter.add(egui::Shape::line(vec![p(0.44, 0.86), p(0.14, 0.86), p(0.14, 0.56)], s));
            painter.line_segment([p(0.14, 0.86), p(0.44, 0.56)], s);
        }

        Icon::Collapse => {
            painter.add(egui::Shape::line(vec![p(0.56, 0.18), p(0.56, 0.44), p(0.82, 0.44)], s));
            painter.line_segment([p(0.86, 0.14), p(0.56, 0.44)], s);
            painter.add(egui::Shape::line(vec![p(0.18, 0.56), p(0.44, 0.56), p(0.44, 0.82)], s));
            painter.line_segment([p(0.14, 0.86), p(0.44, 0.56)], s);
        }

        Icon::Close => {
            painter.line_segment([p(0.20, 0.20), p(0.80, 0.80)], s);
            painter.line_segment([p(0.80, 0.20), p(0.20, 0.80)], s);
        }

        Icon::Back => {
            painter.line_segment([p(0.84, 0.50), p(0.18, 0.50)], s);
            painter.add(egui::Shape::line(
                vec![p(0.44, 0.24), p(0.18, 0.50), p(0.44, 0.76)],
                s,
            ));
        }

        Icon::Snippets => {
            let l = rounded_path(
                &[p(0.38, 0.16), p(0.24, 0.16), p(0.24, 0.46), p(0.14, 0.50), p(0.24, 0.54), p(0.24, 0.84), p(0.38, 0.84)],
                w * 0.06,
                false,
            );
            let r_brace = rounded_path(
                &[p(0.62, 0.16), p(0.76, 0.16), p(0.76, 0.46), p(0.86, 0.50), p(0.76, 0.54), p(0.76, 0.84), p(0.62, 0.84)],
                w * 0.06,
                false,
            );
            painter.add(egui::Shape::line(l, s));
            painter.add(egui::Shape::line(r_brace, s));
        }

        Icon::Plus => {
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.84)], s);
            painter.line_segment([p(0.16, 0.50), p(0.84, 0.50)], s);
        }

        Icon::Minus => {
            painter.line_segment([p(0.16, 0.50), p(0.84, 0.50)], s);
        }
    }
}
