use std::collections::VecDeque;

const MAX_PLOT_POINTS: usize = 300;
const MAX_CHANNELS: usize = 8;

#[derive(Debug, Clone, Default)]
pub struct PlotterBuffer {
    pub channels: Vec<(String, VecDeque<f64>)>,
    pub paused: bool,
}

impl PlotterBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.channels.clear();
    }

    pub fn ingest_line(&mut self, line: &str) {
        if self.paused {
            return;
        }
        let samples = parse_plotter_line(line);
        for (name, value) in samples {
            if let Some((_, series)) = self.channels.iter_mut().find(|(n, _)| *n == name) {
                if series.len() >= MAX_PLOT_POINTS {
                    series.pop_front();
                }
                series.push_back(value);
            } else if self.channels.len() < MAX_CHANNELS {
                let mut q = VecDeque::with_capacity(MAX_PLOT_POINTS);
                q.push_back(value);
                self.channels.push((name, q));
            }
        }
    }
}

/// Parses Arduino Serial Plotter lines:
/// - `temp:23.4 hum:61.2`
/// - `sin=0.5, cos=0.86`
/// - `12.5, 45.2, 88.0`
/// - `512`
pub fn parse_plotter_line(line: &str) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let mut unnamed_idx = 1usize;

    for raw_tok in line.split(|c: char| c == ',' || c == '\t' || c == ';' || c.is_whitespace()) {
        let tok = raw_tok.trim();
        if tok.is_empty() {
            continue;
        }
        if let Some((k, v)) = tok.split_once(':').or_else(|| tok.split_once('=')) {
            if let Ok(num) = v.trim().parse::<f64>() {
                if num.is_finite() {
                    let label = if k.trim().is_empty() {
                        let s = format!("ch{}", unnamed_idx);
                        unnamed_idx += 1;
                        s
                    } else {
                        k.trim().to_string()
                    };
                    out.push((label, num));
                }
            }
        } else if let Ok(num) = tok.parse::<f64>() {
            if num.is_finite() {
                out.push((format!("ch{}", unnamed_idx), num));
                unnamed_idx += 1;
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_and_csv_plotter_lines() {
        let a = parse_plotter_line("temp:24.5 hum:60.2");
        assert_eq!(a, vec![("temp".into(), 24.5), ("hum".into(), 60.2)]);

        let b = parse_plotter_line("10, 20.5, -3.2");
        assert_eq!(
            b,
            vec![("ch1".into(), 10.0), ("ch2".into(), 20.5), ("ch3".into(), -3.2)]
        );

        let c = parse_plotter_line("LED ON");
        assert!(c.is_empty());
    }
}
