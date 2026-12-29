use crate::theme_ui::UiPalette;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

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

/// Custom vector brand logo for FerroIDE — sleek squircle tile with precision duotone bolt.
pub fn brand_logo(ui: &mut Ui, palette: &UiPalette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same(7),
            palette.accent.gamma_multiply(0.16),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(7),
            Stroke::new(1.25_f32, palette.accent.gamma_multiply(0.88)),
            egui::StrokeKind::Inside,
        );
        // Subtle hardware pin micro-dots on top/bottom rim for FerroIDE identity
        let dot_c = palette.accent.gamma_multiply(0.55);
        painter.circle_filled(Pos2::new(rect.left() + 5.0, rect.top() + 5.0), 1.0, dot_c);
        painter.circle_filled(Pos2::new(rect.right() - 5.0, rect.bottom() - 5.0), 1.0, dot_c);
        paint_icon(painter, rect.shrink(5.0), Icon::Bolt, palette.accent);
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
            palette.accent.gamma_multiply(0.20)
        } else if hovered {
            palette.border.gamma_multiply(0.50)
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(7), bg);
        }
        if active {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(7),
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

        paint_icon(ui.painter(), rect.shrink(size * 0.22), icon, fg);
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
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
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

// ============================================================================
// FerroIDE Precision Duotone Vector Primitives
// Geometric 1.5px rounded-cap/rounded-join outlines + soft duotone volume tint
// ============================================================================

#[inline]
fn round_cap(painter: &egui::Painter, pos: Pos2, stroke: Stroke) {
    painter.circle_filled(pos, stroke.width * 0.48, stroke.color);
}

fn line_round(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    painter.line_segment([a, b], stroke);
    round_cap(painter, a, stroke);
    round_cap(painter, b, stroke);
}

fn polyline_round(painter: &egui::Painter, pts: &[Pos2], stroke: Stroke, closed: bool) {
    if pts.len() < 2 {
        return;
    }
    if closed {
        painter.add(egui::Shape::closed_line(pts.to_vec(), stroke));
    } else {
        painter.add(egui::Shape::line(pts.to_vec(), stroke));
        round_cap(painter, pts[0], stroke);
        round_cap(painter, *pts.last().unwrap(), stroke);
    }
}

/// Fillets every corner of a polyline/polygon with smooth quadratic Bezier arcs.
fn rounded_path(pts: &[Pos2], radius: f32, closed: bool) -> Vec<Pos2> {
    let n = pts.len();
    if n < 3 || radius <= 0.01 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n * 5);
    let steps = 4usize;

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
            let x = u * u * a.x + 2.0 * u * t * curr.x + t * t * b.x;
            let y = u * u * a.y + 2.0 * u * t * curr.y + t * t * b.y;
            out.push(Pos2::new(x, y));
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

fn cubic_curve(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            let u2 = u * u;
            let t2 = t * t;
            Pos2::new(
                u2 * u * p0.x + 3.0 * u2 * t * p1.x + 3.0 * u * t2 * p2.x + t2 * t * p3.x,
                u2 * u * p0.y + 3.0 * u2 * t * p1.y + 3.0 * u * t2 * p2.y + t2 * t * p3.y,
            )
        })
        .collect()
}

/// Vector icon painter in FerroIDE's Precision Duotone geometric style:
/// clean ~1.5px rounded-cap/rounded-join silhouettes with soft duotone inner fills
/// and subtle embedded-hardware accents.
pub fn paint_icon(painter: &egui::Painter, r: Rect, icon: Icon, color: Color32) {
    let w = r.width();
    let h = r.height();
    let p = |nx: f32, ny: f32| Pos2::new(r.left() + nx * w, r.top() + ny * h);

    // Light, crisp geometric stroke (proportional to 1.6px on 16-24px grid)
    let sw = (w * 0.092).clamp(1.25, 1.75);
    let thin_sw = (sw * 0.84).clamp(1.05, 1.45);
    let stroke = Stroke::new(sw, color);
    let thin = Stroke::new(thin_sw, color);
    let subtle = Stroke::new(thin_sw, color.gamma_multiply(0.52));

    // Signature FerroIDE duotone fills (differentiates our hardware studio icons)
    let duo = color.gamma_multiply(0.16);
    let duo_soft = color.gamma_multiply(0.11);
    let duo_strong = color.gamma_multiply(0.26);

    match icon {
        Icon::Check => {
            let pts = rounded_path(
                &[p(0.15, 0.54), p(0.40, 0.79), p(0.86, 0.23)],
                w * 0.08,
                false,
            );
            polyline_round(painter, &pts, stroke, false);
        }

        Icon::Bolt => {
            // Precision duotone lightning bolt (2 convex halves for clean fill + smooth rounded outline)
            let top_tri = vec![p(0.58, 0.07), p(0.21, 0.55), p(0.51, 0.55), p(0.53, 0.43)];
            let bot_tri = vec![p(0.49, 0.45), p(0.79, 0.45), p(0.41, 0.93), p(0.48, 0.55)];
            painter.add(egui::Shape::convex_polygon(top_tri, duo_strong, Stroke::NONE));
            painter.add(egui::Shape::convex_polygon(bot_tri, duo_strong, Stroke::NONE));

            let pts = rounded_path(
                &[
                    p(0.58, 0.07),
                    p(0.21, 0.55),
                    p(0.49, 0.55),
                    p(0.41, 0.93),
                    p(0.79, 0.45),
                    p(0.51, 0.45),
                ],
                w * 0.055,
                true,
            );
            polyline_round(painter, &pts, stroke, true);
        }

        Icon::Usb => {
            // Sleek geometric USB branch with smooth curved arms & duotone base hub
            painter.circle_filled(p(0.50, 0.85), w * 0.11, duo_strong);
            painter.circle_stroke(p(0.50, 0.85), w * 0.10, stroke);

            // Central stem + arrowhead
            line_round(painter, p(0.50, 0.75), p(0.50, 0.14), stroke);
            let head = rounded_path(&[p(0.37, 0.27), p(0.50, 0.12), p(0.63, 0.27)], w * 0.04, false);
            polyline_round(painter, &head, stroke, false);

            // Left curved branch -> circular node
            let left_arm = rounded_path(
                &[p(0.50, 0.66), p(0.23, 0.52), p(0.23, 0.38)],
                w * 0.09,
                false,
            );
            polyline_round(painter, &left_arm, thin, false);
            painter.circle_filled(p(0.23, 0.31), w * 0.075, duo_strong);
            painter.circle_stroke(p(0.23, 0.31), w * 0.075, thin);

            // Right curved branch -> rounded square endpoint
            let right_arm = rounded_path(
                &[p(0.50, 0.58), p(0.77, 0.45), p(0.77, 0.35)],
                w * 0.09,
                false,
            );
            polyline_round(painter, &right_arm, thin, false);
            let sq = Rect::from_center_size(p(0.77, 0.28), Vec2::splat(w * 0.15));
            painter.rect_filled(sq, CornerRadius::same(2), duo_strong);
            painter.rect_stroke(sq, CornerRadius::same(2), thin, egui::StrokeKind::Middle);
        }

        Icon::Folder => {
            // Smooth Figma-style folder silhouette + FerroIDE duotone body & subtle crease line
            let body = Rect::from_min_max(p(0.09, 0.31), p(0.91, 0.85));
            painter.rect_filled(body, CornerRadius::same((w * 0.12) as u8), duo);

            let outline = rounded_path(
                &[
                    p(0.09, 0.21),
                    p(0.39, 0.21),
                    p(0.49, 0.32),
                    p(0.91, 0.32),
                    p(0.91, 0.85),
                    p(0.09, 0.85),
                ],
                w * 0.09,
                true,
            );
            polyline_round(painter, &outline, stroke, true);
            // Subtle FerroIDE technical groove inside top of folder
            line_round(painter, p(0.22, 0.47), p(0.56, 0.47), subtle);
        }

        Icon::File => {
            // Rounded document with chamfered corner + soft duotone fill + content lines
            let fill_pts = vec![
                p(0.19, 0.10),
                p(0.58, 0.10),
                p(0.81, 0.33),
                p(0.81, 0.90),
                p(0.19, 0.90),
            ];
            painter.add(egui::Shape::convex_polygon(fill_pts, duo, Stroke::NONE));

            let outline = rounded_path(
                &[
                    p(0.19, 0.10),
                    p(0.58, 0.10),
                    p(0.81, 0.33),
                    p(0.81, 0.90),
                    p(0.19, 0.90),
                ],
                w * 0.085,
                true,
            );
            polyline_round(painter, &outline, stroke, true);

            let fold = rounded_path(&[p(0.57, 0.11), p(0.57, 0.34), p(0.80, 0.34)], w * 0.05, false);
            polyline_round(painter, &fold, thin, false);
            line_round(painter, p(0.32, 0.56), p(0.67, 0.56), subtle);
            line_round(painter, p(0.32, 0.72), p(0.55, 0.72), subtle);
        }

        Icon::FilePlus => {
            let fill_pts = vec![
                p(0.19, 0.10),
                p(0.58, 0.10),
                p(0.81, 0.33),
                p(0.81, 0.90),
                p(0.19, 0.90),
            ];
            painter.add(egui::Shape::convex_polygon(fill_pts, duo, Stroke::NONE));

            let outline = rounded_path(
                &[
                    p(0.19, 0.10),
                    p(0.58, 0.10),
                    p(0.81, 0.33),
                    p(0.81, 0.90),
                    p(0.19, 0.90),
                ],
                w * 0.085,
                true,
            );
            polyline_round(painter, &outline, stroke, true);
            let fold = rounded_path(&[p(0.57, 0.11), p(0.57, 0.33), p(0.80, 0.33)], w * 0.04, false);
            polyline_round(painter, &fold, subtle, false);

            line_round(painter, p(0.50, 0.47), p(0.50, 0.75), stroke);
            line_round(painter, p(0.36, 0.61), p(0.64, 0.61), stroke);
        }

        Icon::Save => {
            // Figma-style floppy disk with rounded body, chamfered top-right, duotone label
            let fill_pts = vec![
                p(0.12, 0.12),
                p(0.72, 0.12),
                p(0.88, 0.28),
                p(0.88, 0.88),
                p(0.12, 0.88),
            ];
            painter.add(egui::Shape::convex_polygon(fill_pts, duo_soft, Stroke::NONE));

            let label_r = Rect::from_min_max(p(0.27, 0.56), p(0.73, 0.87));
            painter.rect_filled(label_r, CornerRadius::same(2), duo_strong);

            let outline = rounded_path(
                &[
                    p(0.12, 0.12),
                    p(0.72, 0.12),
                    p(0.88, 0.28),
                    p(0.88, 0.88),
                    p(0.12, 0.88),
                ],
                w * 0.09,
                true,
            );
            polyline_round(painter, &outline, stroke, true);

            // Top metallic shutter
            let shutter = rounded_path(
                &[p(0.29, 0.13), p(0.29, 0.39), p(0.64, 0.39), p(0.64, 0.13)],
                w * 0.04,
                false,
            );
            polyline_round(painter, &shutter, thin, false);
            // Bottom label frame
            let lbl = rounded_path(
                &[p(0.27, 0.87), p(0.27, 0.56), p(0.73, 0.56), p(0.73, 0.87)],
                w * 0.045,
                false,
            );
            polyline_round(painter, &lbl, thin, false);
        }

        Icon::Refresh => {
            // Smooth 295° precision arc + crisp tangent chevron head (Figma 07/12/19 style)
            let c = r.center();
            let rad = w * 0.36;
            let pts = arc_points(c, rad, -0.62, 4.35, 22);
            polyline_round(painter, &pts, stroke, false);
            let tip = *pts.first().unwrap();
            let head = [
                Pos2::new(tip.x - w * 0.01, tip.y - w * 0.16),
                tip,
                Pos2::new(tip.x - w * 0.17, tip.y - w * 0.01),
            ];
            polyline_round(painter, &head, stroke, false);
        }

        Icon::Package => {
            // Isometric rounded 3D cube (Figma 06/07 style) with FerroIDE duotone top face
            let top_face = vec![p(0.50, 0.09), p(0.87, 0.28), p(0.50, 0.48), p(0.13, 0.28)];
            painter.add(egui::Shape::convex_polygon(top_face, duo_strong, Stroke::NONE));
            let left_face = vec![p(0.13, 0.28), p(0.50, 0.48), p(0.50, 0.91), p(0.13, 0.72)];
            painter.add(egui::Shape::convex_polygon(left_face, duo_soft, Stroke::NONE));

            let hex = rounded_path(
                &[
                    p(0.50, 0.09),
                    p(0.87, 0.28),
                    p(0.87, 0.72),
                    p(0.50, 0.91),
                    p(0.13, 0.72),
                    p(0.13, 0.28),
                ],
                w * 0.075,
                true,
            );
            polyline_round(painter, &hex, stroke, true);
            line_round(painter, p(0.14, 0.29), p(0.50, 0.48), thin);
            line_round(painter, p(0.86, 0.29), p(0.50, 0.48), thin);
            line_round(painter, p(0.50, 0.48), p(0.50, 0.90), thin);
            // Subtle parcel tape seam across top face
            line_round(painter, p(0.32, 0.19), p(0.68, 0.38), subtle);
        }

        Icon::Wrench => {
            // Precision hardware wrench: open C-jaw at top-right + smooth diagonal shank
            let c_jaw = p(0.69, 0.31);
            let rad = w * 0.21;
            painter.circle_filled(c_jaw, rad * 0.75, duo);

            // Open C-arc (leaves clean wrench jaw mouth open toward top-right)
            let jaw = arc_points(c_jaw, rad, 0.15, TAU - 1.35, 16);
            polyline_round(painter, &jaw, stroke, false);
            // Jaw inner notch
            let notch = rounded_path(
                &[
                    *jaw.last().unwrap(),
                    Pos2::new(c_jaw.x - w * 0.02, c_jaw.y + w * 0.02),
                    *jaw.first().unwrap(),
                ],
                w * 0.03,
                false,
            );
            polyline_round(painter, &notch, thin, false);

            // Handle shank with rounded pommel
            line_round(painter, p(0.52, 0.48), p(0.20, 0.80), stroke);
            painter.circle_filled(p(0.19, 0.81), w * 0.08, duo_strong);
            painter.circle_stroke(p(0.19, 0.81), w * 0.08, thin);
        }

        Icon::Puzzle => {
            // Clean modular plugin tile (Figma grid/module vibe) with 2 smooth connector tabs
            let body = Rect::from_min_max(p(0.14, 0.28), p(0.72, 0.86));
            painter.rect_filled(body, CornerRadius::same((w * 0.13) as u8), duo);
            painter.rect_stroke(
                body,
                CornerRadius::same((w * 0.13) as u8),
                stroke,
                egui::StrokeKind::Middle,
            );

            // Top connector nub
            let top_nub = arc_points(p(0.43, 0.24), w * 0.105, PI + 0.2, TAU - 0.2, 10);
            polyline_round(painter, &top_nub, stroke, false);
            // Right connector nub
            let right_nub = arc_points(p(0.76, 0.57), w * 0.105, -FRAC_PI_2 + 0.2, FRAC_PI_2 - 0.2, 10);
            polyline_round(painter, &right_nub, stroke, false);
            // Inner hardware center dot
            painter.circle_filled(p(0.43, 0.57), w * 0.065, color.gamma_multiply(0.55));
        }

        Icon::Server => {
            // Two sleek stacked rack nodes (inspired by Figma section 18 network/archive)
            let top = Rect::from_min_max(p(0.11, 0.15), p(0.89, 0.45));
            let bot = Rect::from_min_max(p(0.11, 0.55), p(0.89, 0.85));
            let cr = CornerRadius::same((w * 0.12) as u8);
            painter.rect_filled(top, cr, duo);
            painter.rect_filled(bot, cr, duo);
            painter.rect_stroke(top, cr, stroke, egui::StrokeKind::Middle);
            painter.rect_stroke(bot, cr, stroke, egui::StrokeKind::Middle);

            // Status LEDs + vent bars
            painter.circle_filled(p(0.26, 0.30), w * 0.055, color);
            painter.circle_filled(p(0.26, 0.70), w * 0.055, color);
            line_round(painter, p(0.45, 0.30), p(0.75, 0.30), subtle);
            line_round(painter, p(0.45, 0.70), p(0.75, 0.70), subtle);
        }

        Icon::Settings => {
            // Signature 6-tooth smooth precision gear (modeled directly on Figma 01/19 gear!)
            let c = r.center();
            let r_out = w * 0.43;
            let r_in = w * 0.315;
            let mut raw = Vec::with_capacity(24);
            for i in 0..6 {
                let base = -FRAC_PI_2 + (i as f32) * (TAU / 6.0);
                let step = TAU / 24.0;
                raw.push(Pos2::new(c.x + (base - step * 0.85).cos() * r_out, c.y + (base - step * 0.85).sin() * r_out));
                raw.push(Pos2::new(c.x + (base + step * 0.85).cos() * r_out, c.y + (base + step * 0.85).sin() * r_out));
                raw.push(Pos2::new(c.x + (base + step * 1.45).cos() * r_in, c.y + (base + step * 1.45).sin() * r_in));
                raw.push(Pos2::new(c.x + (base + step * 2.55).cos() * r_in, c.y + (base + step * 2.55).sin() * r_in));
            }
            painter.circle_filled(c, r_in * 0.96, duo);
            let gear = rounded_path(&raw, w * 0.045, true);
            polyline_round(painter, &gear, stroke, true);
            painter.circle_stroke(c, w * 0.145, stroke);
        }

        Icon::Terminal => {
            // Rounded terminal window frame + duotone screen + crisp >_ prompt
            let frame = Rect::from_min_max(p(0.09, 0.15), p(0.91, 0.85));
            let cr = CornerRadius::same((w * 0.14) as u8);
            painter.rect_filled(frame, cr, duo);
            painter.rect_stroke(frame, cr, stroke, egui::StrokeKind::Middle);

            let chev = rounded_path(&[p(0.25, 0.37), p(0.43, 0.51), p(0.25, 0.65)], w * 0.04, false);
            polyline_round(painter, &chev, stroke, false);
            line_round(painter, p(0.51, 0.65), p(0.75, 0.65), stroke);
        }

        Icon::Console => {
            // Serial monitor window with top bar header (Figma 05/17 panel style) + log lines
            let frame = Rect::from_min_max(p(0.09, 0.15), p(0.91, 0.85));
            let cr = CornerRadius::same((w * 0.14) as u8);
            painter.rect_filled(frame, cr, duo_soft);

            let header = Rect::from_min_max(p(0.10, 0.16), p(0.90, 0.34));
            painter.rect_filled(
                header,
                CornerRadius {
                    nw: (w * 0.12) as u8,
                    ne: (w * 0.12) as u8,
                    sw: 0,
                    se: 0,
                },
                duo_strong,
            );
            painter.rect_stroke(frame, cr, stroke, egui::StrokeKind::Middle);
            line_round(painter, p(0.11, 0.34), p(0.89, 0.34), thin);

            line_round(painter, p(0.23, 0.52), p(0.74, 0.52), thin);
            line_round(painter, p(0.23, 0.68), p(0.56, 0.68), subtle);
        }

        Icon::Wave => {
            // Crisp ECG / Oscilloscope waveform (Figma 06 pulse icon) + live sample dot
            let pts = rounded_path(
                &[
                    p(0.08, 0.54),
                    p(0.27, 0.54),
                    p(0.39, 0.19),
                    p(0.57, 0.82),
                    p(0.71, 0.44),
                    p(0.92, 0.44),
                ],
                w * 0.045,
                false,
            );
            polyline_round(painter, &pts, stroke, false);
            painter.circle_filled(p(0.39, 0.19), w * 0.065, color);
        }

        Icon::Warning => {
            // Soft-cornered alert triangle (Figma 20 style) + duotone fill + exclamation
            let fill_pts = vec![p(0.50, 0.12), p(0.90, 0.85), p(0.10, 0.85)];
            painter.add(egui::Shape::convex_polygon(fill_pts, duo, Stroke::NONE));

            let tri = rounded_path(&[p(0.50, 0.11), p(0.91, 0.86), p(0.09, 0.86)], w * 0.10, true);
            polyline_round(painter, &tri, stroke, true);
            line_round(painter, p(0.50, 0.39), p(0.50, 0.60), stroke);
            painter.circle_filled(p(0.50, 0.73), w * 0.055, color);
        }

        Icon::Chip => {
            // Signature FerroIDE MCU chip: rounded die + inner silicon core + precision pins
            let die = Rect::from_min_max(p(0.25, 0.25), p(0.75, 0.75));
            let cr = CornerRadius::same((w * 0.11) as u8);
            painter.rect_filled(die, cr, duo);
            painter.rect_stroke(die, cr, stroke, egui::StrokeKind::Middle);

            // Inner silicon core mark (distinct FerroIDE detail)
            let core = Rect::from_min_max(p(0.39, 0.39), p(0.61, 0.61));
            painter.rect_filled(core, CornerRadius::same(2), duo_strong);
            painter.rect_stroke(core, CornerRadius::same(2), subtle, egui::StrokeKind::Middle);

            for t in [0.37, 0.50, 0.63] {
                line_round(painter, p(t, 0.09), p(t, 0.24), thin);
                line_round(painter, p(t, 0.76), p(t, 0.91), thin);
                line_round(painter, p(0.09, t), p(0.24, t), thin);
                line_round(painter, p(0.76, t), p(0.91, t), thin);
            }
        }

        Icon::List => {
            // Balanced 3-row list with crisp round bullets (Figma 20 style)
            for (y, end_x) in [(0.24, 0.88), (0.50, 0.88), (0.76, 0.72)] {
                painter.circle_filled(p(0.16, y), w * 0.055, color);
                line_round(painter, p(0.36, y), p(end_x, y), thin);
            }
        }

        Icon::Search => {
            // Precision magnifier (Figma 12/17 style) with soft duotone lens fill
            let lens_c = p(0.43, 0.43);
            let rad = w * 0.28;
            painter.circle_filled(lens_c, rad, duo_soft);
            painter.circle_stroke(lens_c, rad, stroke);
            line_round(painter, p(0.64, 0.64), p(0.88, 0.88), stroke);
        }

        Icon::Play => {
            // Solid rounded play triangle (Figma 05 player style)
            let pts = rounded_path(&[p(0.26, 0.16), p(0.84, 0.50), p(0.26, 0.84)], w * 0.08, true);
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }

        Icon::Stop => {
            // Solid rounded square (Figma 05 player style)
            painter.rect_filled(
                Rect::from_min_max(p(0.20, 0.20), p(0.80, 0.80)),
                CornerRadius::same((w * 0.14) as u8),
                color,
            );
        }

        Icon::Reset => {
            // Smooth undo/reset return arrow (exact curve spirit of Figma 01/19!)
            let head = rounded_path(&[p(0.40, 0.16), p(0.16, 0.38), p(0.40, 0.60)], w * 0.04, false);
            polyline_round(painter, &head, stroke, false);

            let mut path = vec![p(0.19, 0.38), p(0.62, 0.38)];
            let arc = arc_points(p(0.62, 0.61), w * 0.23, -FRAC_PI_2, FRAC_PI_2, 12);
            path.extend(arc);
            path.push(p(0.38, 0.84));
            polyline_round(painter, &path, stroke, false);
        }

        Icon::Trash => {
            // Figma 01/02/19 trash bin: lid bar + handle + tapered rounded body + subtle ribs
            let fill_pts = vec![p(0.23, 0.27), p(0.77, 0.27), p(0.71, 0.88), p(0.29, 0.88)];
            painter.add(egui::Shape::convex_polygon(fill_pts, duo, Stroke::NONE));

            line_round(painter, p(0.13, 0.27), p(0.87, 0.27), stroke);
            let handle = rounded_path(
                &[p(0.36, 0.26), p(0.36, 0.13), p(0.64, 0.13), p(0.64, 0.26)],
                w * 0.045,
                false,
            );
            polyline_round(painter, &handle, thin, false);

            let body = rounded_path(
                &[p(0.23, 0.27), p(0.29, 0.88), p(0.71, 0.88), p(0.77, 0.27)],
                w * 0.07,
                false,
            );
            polyline_round(painter, &body, stroke, false);
            line_round(painter, p(0.42, 0.43), p(0.44, 0.72), subtle);
            line_round(painter, p(0.58, 0.43), p(0.56, 0.72), subtle);
        }

        Icon::Send => {
            // Sleek geometric paper plane with duotone wing & crease
            let upper = vec![p(0.11, 0.18), p(0.89, 0.50), p(0.31, 0.50)];
            painter.add(egui::Shape::convex_polygon(upper, duo_strong, Stroke::NONE));
            let lower = vec![p(0.31, 0.50), p(0.89, 0.50), p(0.11, 0.82)];
            painter.add(egui::Shape::convex_polygon(lower, duo_soft, Stroke::NONE));

            let plane = rounded_path(
                &[p(0.11, 0.18), p(0.89, 0.50), p(0.11, 0.82), p(0.29, 0.50)],
                w * 0.055,
                true,
            );
            polyline_round(painter, &plane, stroke, true);
            line_round(painter, p(0.30, 0.50), p(0.64, 0.50), subtle);
        }

        Icon::Sparkle => {
            // Smooth 4-point AI star drawn as 4 independent concave arcs (zero sharp-miter spikes!)
            let top = p(0.44, 0.12);
            let right = p(0.84, 0.52);
            let bottom = p(0.44, 0.92);
            let left = p(0.06, 0.52);
            let ctrl = p(0.44, 0.52);

            // Soft duotone core diamond (strictly convex)
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.44, 0.24), p(0.70, 0.52), p(0.44, 0.80), p(0.18, 0.52)],
                duo,
                Stroke::NONE,
            ));

            // 4 separate open quadratic curves with round caps -> silky tips, zero miter artifacts
            for (a, b) in [(top, right), (right, bottom), (bottom, left), (left, top)] {
                let seg = quad_curve(a, ctrl, b, 8);
                polyline_round(painter, &seg, thin, false);
            }

            // Crisp satellite spark in top-right (FerroIDE AI accent)
            line_round(painter, p(0.81, 0.10), p(0.81, 0.26), thin);
            line_round(painter, p(0.73, 0.18), p(0.89, 0.18), thin);
        }

        Icon::Download => {
            // Figma 18 tray-download icon: crisp arrow + rounded bottom dock
            line_round(painter, p(0.50, 0.13), p(0.50, 0.64), stroke);
            let head = rounded_path(&[p(0.30, 0.45), p(0.50, 0.66), p(0.70, 0.45)], w * 0.04, false);
            polyline_round(painter, &head, stroke, false);

            let tray = rounded_path(
                &[p(0.14, 0.68), p(0.14, 0.87), p(0.86, 0.87), p(0.86, 0.68)],
                w * 0.09,
                false,
            );
            polyline_round(painter, &tray, stroke, false);
        }

        Icon::Copy => {
            // Exact Figma 01/02/21 layered rounded squares + FerroIDE duotone foreground sheet
            let front = Rect::from_min_max(p(0.35, 0.35), p(0.88, 0.88));
            let cr = CornerRadius::same((w * 0.12) as u8);
            painter.rect_filled(front, cr, duo);
            painter.rect_stroke(front, cr, stroke, egui::StrokeKind::Middle);

            let back = rounded_path(
                &[
                    p(0.64, 0.25),
                    p(0.64, 0.12),
                    p(0.12, 0.12),
                    p(0.12, 0.64),
                    p(0.25, 0.64),
                ],
                w * 0.11,
                false,
            );
            polyline_round(painter, &back, stroke, false);
        }

        Icon::Expand => {
            // Exact Figma 01/19 diagonal expand arrows
            let tr = rounded_path(&[p(0.55, 0.14), p(0.86, 0.14), p(0.86, 0.45)], w * 0.04, false);
            polyline_round(painter, &tr, stroke, false);
            line_round(painter, p(0.85, 0.15), p(0.56, 0.44), stroke);

            let bl = rounded_path(&[p(0.45, 0.86), p(0.14, 0.86), p(0.14, 0.55)], w * 0.04, false);
            polyline_round(painter, &bl, stroke, false);
            line_round(painter, p(0.15, 0.85), p(0.44, 0.56), stroke);
        }

        Icon::Collapse => {
            // Exact Figma 19 diagonal collapse arrows pointing inward
            let tr = rounded_path(&[p(0.56, 0.18), p(0.56, 0.44), p(0.82, 0.44)], w * 0.04, false);
            polyline_round(painter, &tr, stroke, false);
            line_round(painter, p(0.86, 0.14), p(0.57, 0.43), stroke);

            let bl = rounded_path(&[p(0.18, 0.56), p(0.44, 0.56), p(0.44, 0.82)], w * 0.04, false);
            polyline_round(painter, &bl, stroke, false);
            line_round(painter, p(0.14, 0.86), p(0.43, 0.57), stroke);
        }

        Icon::Close => {
            line_round(painter, p(0.20, 0.20), p(0.80, 0.80), stroke);
            line_round(painter, p(0.80, 0.20), p(0.20, 0.80), stroke);
        }

        Icon::Back => {
            // Figma 17 crisp left arrow
            line_round(painter, p(0.84, 0.50), p(0.18, 0.50), stroke);
            let head = rounded_path(&[p(0.44, 0.23), p(0.17, 0.50), p(0.44, 0.77)], w * 0.04, false);
            polyline_round(painter, &head, stroke, false);
        }

        Icon::Snippets => {
            // Smooth cubic-Bezier curly braces { } + subtle center code dot
            let mut left = cubic_curve(p(0.38, 0.14), p(0.22, 0.14), p(0.28, 0.48), p(0.12, 0.50), 8);
            left.extend(cubic_curve(p(0.12, 0.50), p(0.28, 0.52), p(0.22, 0.86), p(0.38, 0.86), 8));
            polyline_round(painter, &left, stroke, false);

            let mut right = cubic_curve(p(0.62, 0.14), p(0.78, 0.14), p(0.72, 0.48), p(0.88, 0.50), 8);
            right.extend(cubic_curve(p(0.88, 0.50), p(0.72, 0.52), p(0.78, 0.86), p(0.62, 0.86), 8));
            polyline_round(painter, &right, stroke, false);

            painter.circle_filled(p(0.50, 0.50), w * 0.055, color.gamma_multiply(0.65));
        }

        Icon::Plus => {
            line_round(painter, p(0.50, 0.16), p(0.50, 0.84), stroke);
            line_round(painter, p(0.16, 0.50), p(0.84, 0.50), stroke);
        }

        Icon::Minus => {
            line_round(painter, p(0.16, 0.50), p(0.84, 0.50), stroke);
        }
    }
}
