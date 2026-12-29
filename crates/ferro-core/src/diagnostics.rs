use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompilerDiagnostic {
    pub severity: DiagnosticSeverity,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// Stateful parser for streaming compiler stderr lines from `rustc`/`cargo` and `gcc`/`arduino-cli`.
#[derive(Debug, Default)]
pub struct DiagnosticParser {
    pending_rust: Option<(DiagnosticSeverity, String)>,
}

impl DiagnosticParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed_line(&mut self, line: &str) -> Option<CompilerDiagnostic> {
        let trimmed = line.trim();

        // 1. Rust header line: `error[E0425]: ...` or `warning: ...`
        if trimmed.starts_with("error[") || trimmed.starts_with("error:") {
            self.pending_rust = Some((DiagnosticSeverity::Error, trimmed.to_string()));
            return None;
        }
        if trimmed.starts_with("warning:") || trimmed.starts_with("warning[") {
            self.pending_rust = Some((DiagnosticSeverity::Warning, trimmed.to_string()));
            return None;
        }

        // 2. Rust location line: `--> src/main.rs:14:9`
        if let Some(rest) = trimmed.strip_prefix("--> ") {
            if let Some((file, line_no, col_no)) = parse_file_line_col(rest) {
                let (severity, message) = self
                    .pending_rust
                    .take()
                    .unwrap_or((DiagnosticSeverity::Error, "Rust compiler error".to_string()));
                return Some(CompilerDiagnostic {
                    severity,
                    file,
                    line: line_no,
                    column: col_no,
                    message,
                });
            }
        }

        // 3. GCC / Clang / Arduino-CLI line: `C:\foo\sketch.ino:12:5: error: expected ';'`
        for (marker, sev) in [
            (": error: ", DiagnosticSeverity::Error),
            (": fatal error: ", DiagnosticSeverity::Error),
            (": warning: ", DiagnosticSeverity::Warning),
        ] {
            if let Some(pos) = trimmed.find(marker) {
                let loc = &trimmed[..pos];
                let msg = trimmed[pos + marker.len()..].trim().to_string();
                if let Some((file, line_no, col_no)) = parse_file_line_col(loc) {
                    return Some(CompilerDiagnostic {
                        severity: sev,
                        file,
                        line: line_no,
                        column: col_no,
                        message: msg,
                    });
                }
            }
        }

        None
    }
}

fn parse_file_line_col(loc: &str) -> Option<(String, usize, usize)> {
    let mut parts = loc.rsplitn(3, ':');
    let col_str = parts.next()?.trim();
    let line_str = parts.next()?.trim();
    let file_part = parts.next()?.trim();

    if let (Ok(col), Ok(line)) = (col_str.parse::<usize>(), line_str.parse::<usize>()) {
        return Some((file_part.to_string(), line, col));
    }

    // Fallback: file:line (without column)
    let mut parts2 = loc.rsplitn(2, ':');
    let line_only = parts2.next()?.trim();
    let file_only = parts2.next()?.trim();
    let line = line_only.parse::<usize>().ok()?;
    Some((file_only.to_string(), line, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rustc_and_gcc_diagnostics() {
        let mut p = DiagnosticParser::new();
        assert!(p.feed_line("error[E0425]: cannot find value `x`").is_none());
        let d = p
            .feed_line("  --> src/main.rs:27:13")
            .expect("rust diagnostic");
        assert_eq!(d.severity, DiagnosticSeverity::Error);
        assert_eq!(d.file, "src/main.rs");
        assert_eq!(d.line, 27);
        assert_eq!(d.column, 13);

        let d2 = p
            .feed_line(r"C:\sketches\blink\blink.ino:14:3: error: expected ';' before 'delay'")
            .expect("gcc diagnostic");
        assert_eq!(d2.severity, DiagnosticSeverity::Error);
        assert_eq!(d2.file, r"C:\sketches\blink\blink.ino");
        assert_eq!(d2.line, 14);
        assert_eq!(d2.column, 3);
    }
}
