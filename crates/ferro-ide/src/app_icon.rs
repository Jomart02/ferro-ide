use egui::IconData;

/// Generates a clean, minimal 64x64 RGBA FerroIDE logo icon
/// (dark rounded square + crisp orange rim + simple geometric lightning bolt).
pub fn generate_app_icon() -> IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (fx - 32.0).abs();
            let dy = (fy - 32.0).abs();

            let qx = (dx - 15.0).max(0.0);
            let qy = (dy - 15.0).max(0.0);
            let sdf = (qx * qx + qy * qy).sqrt() - 13.0;

            if sdf > 0.75 {
                continue;
            }

            let alpha = (1.0 - (sdf + 0.25).clamp(0.0, 1.0)) * 255.0;
            let mut r = 24.0_f32;
            let mut g = 27.0_f32;
            let mut b = 34.0_f32;

            // Clean uniform rim
            if sdf > -2.5 {
                r = 245.0;
                g = 132.0;
                b = 62.0;
            }

            // Clean uniform-stroke bolt
            let edge_d = dist_to_bolt_edges(fx / 64.0, fy / 64.0) * 64.0;
            if edge_d < 2.2 {
                let t = (1.0 - (edge_d - 1.2).max(0.0)).clamp(0.0, 1.0);
                r = r * (1.0 - t) + 245.0 * t;
                g = g * (1.0 - t) + 132.0 * t;
                b = b * (1.0 - t) + 62.0 * t;
            }

            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = r.clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = alpha as u8;
        }
    }

    IconData {
        rgba,
        width: size,
        height: size,
    }
}

const BOLT_POLY: &[(f32, f32)] = &[
    (0.56, 0.16),
    (0.26, 0.54),
    (0.49, 0.54),
    (0.43, 0.84),
    (0.74, 0.46),
    (0.51, 0.46),
];

fn dist_to_bolt_edges(x: f32, y: f32) -> f32 {
    let mut min_d = f32::MAX;
    for i in 0..BOLT_POLY.len() {
        let (ax, ay) = BOLT_POLY[i];
        let (bx, by) = BOLT_POLY[(i + 1) % BOLT_POLY.len()];
        let vx = bx - ax;
        let vy = by - ay;
        let wx = x - ax;
        let wy = y - ay;
        let len2 = vx * vx + vy * vy;
        let t = if len2 > 1e-8 {
            ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let px = ax + vx * t;
        let py = ay + vy * t;
        let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
        if d < min_d {
            min_d = d;
        }
    }
    min_d
}
