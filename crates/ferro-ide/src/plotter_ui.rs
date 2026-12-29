use crate::icons::{icon_button_sized, Icon};
use crate::theme_ui::UiPalette;
use egui::{Color32, FontId, Pos2, Rect, RichText, Stroke, Ui, Vec2};
use ferro_core::{PlotterBuffer, UiLanguage};

const CHANNEL_COLORS: &[Color32] = &[
    Color32::from_rgb(76, 201, 240),
    Color32::from_rgb(245, 130, 62),
    Color32::from_rgb(122, 230, 134),
    Color32::from_rgb(207, 138, 232),
    Color32::from_rgb(255, 214, 102),
    Color32::from_rgb(255, 107, 129),
    Color32::from_rgb(130, 177, 255),
    Color32::from_rgb(178, 255, 89),
];

pub fn show_serial_plotter(
    ui: &mut Ui,
    plotter: &mut PlotterBuffer,
    lang: UiLanguage,
    palette: &UiPalette,
    demo_phase: &mut f64,
) {
    ui.horizontal_wrapped(|ui| {
        let pause_icon = if plotter.paused {
            Icon::Play
        } else {
            Icon::Stop
        };
        let pause_tip = if plotter.paused {
            lang.tr("Продолжить запись графика", "Resume plotter")
        } else {
            lang.tr("Пауза графика", "Pause plotter")
        };
        if icon_button_sized(ui, pause_icon, 26.0, palette, plotter.paused, true, None, pause_tip)
            .clicked()
        {
            plotter.paused = !plotter.paused;
        }
        if icon_button_sized(
            ui,
            Icon::Trash,
            26.0,
            palette,
            false,
            true,
            None,
            lang.tr("Очистить график", "Clear plotter"),
        )
        .clicked()
        {
            plotter.clear();
        }
        if icon_button_sized(
            ui,
            Icon::Wave,
            26.0,
            palette,
            false,
            true,
            Some(palette.accent),
            lang.tr(
                "Сгенерировать тестовый сигнал (sin/cos)",
                "Inject sample sine/cosine wave",
            ),
        )
        .clicked()
        {
            for _ in 0..40 {
                *demo_phase += 0.18;
                let s = demo_phase.sin() * 50.0 + 50.0;
                let c = demo_phase.cos() * 35.0 + 50.0;
                plotter.ingest_line(&format!("sin:{:.2} cos:{:.2}", s, c));
            }
        }

        ui.separator();
        for (idx, (name, series)) in plotter.channels.iter().enumerate() {
            let color = CHANNEL_COLORS[idx % CHANNEL_COLORS.len()];
            let latest = series
                .back()
                .map(|v| format!("{:.2}", v))
                .unwrap_or_else(|| "—".into());
            ui.label(
                RichText::new(format!("■ {}: {}", name, latest))
                    .strong()
                    .color(color),
            );
        }
    });

    ui.add_space(4.0);

    let desired = Vec2::new(ui.available_width().max(200.0), ui.available_height().max(110.0));
    let (rect, _resp) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 4.0, palette.bg_editor);
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );

    if plotter.channels.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            lang.tr(
                "Ожидание числовых данных из Serial (формат: `temp:24.5 hum:60.1` или `12, 34, 56`)...",
                "Waiting for numeric Serial data (format: `temp:24.5 hum:60.1` or `12, 34, 56`)...",
            ),
            FontId::proportional(13.0),
            palette.text_muted,
        );
        return;
    }

    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    let mut max_len = 2usize;

    for (_, series) in &plotter.channels {
        max_len = max_len.max(series.len());
        for &v in series {
            if v < min_v {
                min_v = v;
            }
            if v > max_v {
                max_v = v;
            }
        }
    }

    if !min_v.is_finite() || !max_v.is_finite() {
        return;
    }
    if (max_v - min_v).abs() < 1e-6 {
        min_v -= 1.0;
        max_v += 1.0;
    } else {
        let pad = (max_v - min_v) * 0.1;
        min_v -= pad;
        max_v += pad;
    }

    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 52.0, rect.top() + 10.0),
        Pos2::new(rect.right() - 10.0, rect.bottom() - 10.0),
    );

    let grid_steps = 4;
    for s in 0..=grid_steps {
        let t = s as f32 / grid_steps as f32;
        let y = inner.bottom() - t * inner.height();
        let val = min_v + (t as f64) * (max_v - min_v);
        painter.line_segment(
            [Pos2::new(inner.left(), y), Pos2::new(inner.right(), y)],
            Stroke::new(1.0_f32, palette.border.gamma_multiply(0.45)),
        );
        painter.text(
            Pos2::new(rect.left() + 4.0, y),
            egui::Align2::LEFT_CENTER,
            format!("{:.1}", val),
            FontId::monospace(10.5),
            palette.text_muted,
        );
    }

    for (idx, (_, series)) in plotter.channels.iter().enumerate() {
        if series.len() < 2 {
            continue;
        }
        let color = CHANNEL_COLORS[idx % CHANNEL_COLORS.len()];
        let pts: Vec<Pos2> = series
            .iter()
            .enumerate()
            .map(|(i, &val)| {
                let x = inner.left()
                    + (i as f32 / (max_len - 1).max(1) as f32) * inner.width();
                let norm = ((val - min_v) / (max_v - min_v)) as f32;
                let y = inner.bottom() - norm * inner.height();
                Pos2::new(x, y)
            })
            .collect();
        painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, color)));
    }
}
