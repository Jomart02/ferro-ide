use egui::IconData;

/// Generates a crisp 64x64 RGBA FerroIDE logo icon in the Precision Duotone style
/// (dark rounded squircle + warm Rust-orange rim + precision duotone lightning bolt + micro hardware dots).
pub fn generate_app_icon() -> IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (fx - 32.0).abs();
            let dy = (fy - 32.0).abs();

            // Sleek squircle rounded-rect SDF (half-size 28.5, corner radius 14.0)
            let qx = (dx - 14.5).max(0.0);
            let qy = (dy - 14.5).max(0.0);
            let sdf = (qx * qx + qy * qy).sqrt() - 14.0;

            if sdf > 0.8 {
                continue;
            }

            let alpha = (1.0 - (sdf + 0.25).clamp(0.0, 1.0)) * 255.0;

            // Deep slate-obsidian background gradient
            let grad = (fy / 64.0).clamp(0.0, 1.0);
            let mut r = (20.0 + grad * 10.0) as f32;
            let mut g = (23.0 + grad * 10.0) as f32;
            let mut b = (30.0 + grad * 12.0) as f32;

            // Precision 2px Rust-orange outer rim
            if sdf > -2.4 {
                let rim_t = ((sdf + 2.4) / 2.4).clamp(0.0, 1.0);
                r = 245.0 * (0.85 + 0.15 * rim_t);
                g = 132.0 * (0.85 + 0.15 * rim_t);
                b = 62.0 * (0.85 + 0.15 * rim_t);
            }

            // Subtle hardware corner pin micro-dots (matching brand_logo)
            let d_tl = ((fx - 14.5).powi(2) + (fy - 14.5).powi(2)).sqrt();
            let d_br = ((fx - 49.5).powi(2) + (fy - 49.5).powi(2)).sqrt();
            if d_tl < 2.2 || d_br < 2.2 {
                r = 245.0 * 0.65 + r * 0.35;
                g = 132.0 * 0.65 + g * 0.35;
                b = 62.0 * 0.65 + b * 0.35;
            }

            // Precision duotone bolt (soft warm fill + crisp bright outline)
            let nx = fx / 64.0;
            let ny = fy / 64.0;
            let edge_d = dist_to_bolt_edges(nx, ny) * 64.0;
            if point_in_bolt(nx, ny) {
                // Warm duotone fill inside bolt
                r = r * 0.62 + 250.0 * 0.38;
                g = g * 0.62 + 142.0 * 0.38;
                b = b * 0.62 + 66.0 * 0.38;
            }
            if edge_d < 2.1 {
                let t = (1.0 - (edge_d - 1.1).max(0.0) / 1.0).clamp(0.0, 1.0);
                r = r * (1.0 - t) + 252.0 * t;
                g = g * (1.0 - t) + 146.0 * t;
                b = b * (1.0 - t) + 68.0 * t;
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
    (0.56, 0.17),
    (0.27, 0.54),
    (0.49, 0.54),
    (0.43, 0.83),
    (0.73, 0.46),
    (0.51, 0.46),
];

fn point_in_bolt(x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = BOLT_POLY.len() - 1;
    for i in 0..BOLT_POLY.len() {
        let (xi, yi) = BOLT_POLY[i];
        let (xj, yj) = BOLT_POLY[j];
        let intersect =
            ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi + 1e-6) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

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
