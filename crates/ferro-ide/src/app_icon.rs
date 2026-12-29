use egui::IconData;

/// Generates a crisp 64x64 RGBA FerroIDE logo icon (dark rounded tile + vibrant Rust-orange bolt)
/// so the window titlebar and Windows taskbar show FerroIDE's brand instead of eframe's default `e`.
pub fn generate_app_icon() -> IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (fx - 32.0).abs();
            let dy = (fy - 32.0).abs();

            // Rounded rectangle SDF (half-size 28, corner radius 11)
            let qx = (dx - 17.0).max(0.0);
            let qy = (dy - 17.0).max(0.0);
            let sdf = (qx * qx + qy * qy).sqrt() - 11.0;

            if sdf > 0.7 {
                continue;
            }

            let alpha = (1.0 - (sdf + 0.3).clamp(0.0, 1.0)) * 255.0;

            // Background dark obsidian gradient
            let grad = (fy / 64.0).clamp(0.0, 1.0);
            let mut r = (24.0 + grad * 8.0) as u8;
            let mut g = (28.0 + grad * 8.0) as u8;
            let mut b = (36.0 + grad * 10.0) as u8;

            // Subtle orange border rim
            if sdf > -2.3 {
                r = 245;
                g = 130;
                b = 62;
            }

            // Crisp lightning bolt polygon inside
            if point_in_bolt(fx / 64.0, fy / 64.0) {
                r = 250;
                g = 142;
                b = 66;
            }

            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = alpha as u8;
        }
    }

    IconData {
        rgba,
        width: size,
        height: size,
    }
}

fn point_in_bolt(x: f32, y: f32) -> bool {
    const POLY: &[(f32, f32)] = &[
        (0.57, 0.16),
        (0.27, 0.54),
        (0.49, 0.54),
        (0.41, 0.84),
        (0.73, 0.45),
        (0.51, 0.45),
    ];
    let mut inside = false;
    let mut j = POLY.len() - 1;
    for i in 0..POLY.len() {
        let (xi, yi) = POLY[i];
        let (xj, yj) = POLY[j];
        let intersect = ((yi > y) != (yj > y))
            && (x < (xj - xi) * (y - yi) / (yj - yi + 1e-6) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}
