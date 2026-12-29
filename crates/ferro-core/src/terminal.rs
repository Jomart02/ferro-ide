use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

const MAX_TERM_LINES: usize = 2500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnsiColor {
    Default,
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledSpan {
    pub text: String,
    pub fg: AnsiColor,
    pub bold: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TerminalLine {
    pub spans: Vec<StyledSpan>,
}

impl TerminalLine {
    pub fn plain(text: impl Into<String>, fg: AnsiColor) -> Self {
        Self {
            spans: vec![StyledSpan {
                text: text.into(),
                fg,
                bold: false,
            }],
        }
    }

    pub fn plain_text(&self) -> String {
        let mut s = String::new();
        for sp in &self.spans {
            s.push_str(&sp.text);
        }
        s
    }
}

/// Real PTY-backed embedded terminal (Windows ConPTY / Unix PTY) with live ANSI color decoding!
/// Supports PowerShell, cargo, ferro, arduino-cli, and interactive AI CLIs (`claude`, `codex`, `gemini`).
pub struct EmbeddedTerminal {
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Option<Box<dyn Write + Send>>,
    child: Option<Box<dyn portable_pty::Child + Send + Sync>>,
    lines: Arc<Mutex<VecDeque<TerminalLine>>>,
    shell_name: String,
}

impl Default for EmbeddedTerminal {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbeddedTerminal {
    pub fn new() -> Self {
        Self {
            master: None,
            writer: None,
            child: None,
            lines: Arc::new(Mutex::new(VecDeque::with_capacity(256))),
            shell_name: if cfg!(target_os = "windows") {
                "PowerShell (ConPTY)".to_string()
            } else {
                "Shell (PTY)".to_string()
            },
        }
    }

    pub fn is_running(&self) -> bool {
        self.writer.is_some()
    }

    pub fn shell_name(&self) -> &str {
        &self.shell_name
    }

    pub fn start(&mut self, cwd: Option<&Path>, mcp_port: u16) -> Result<(), String> {
        self.stop();

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 28,
                cols: 120,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to open PTY: {}", e))?;

        let mut cmd = if cfg!(target_os = "windows") {
            let mut c = CommandBuilder::new("powershell.exe");
            c.arg("-NoLogo");
            c
        } else {
            let shell = std::env::var("SHELL")
                .ok()
                .filter(|s| !s.trim().is_empty() && Path::new(s).exists())
                .unwrap_or_else(|| {
                    if Path::new("/bin/bash").exists() {
                        "/bin/bash".to_string()
                    } else {
                        "/bin/sh".to_string()
                    }
                });
            CommandBuilder::new(shell)
        };

        cmd.env("FERRO_MCP_URL", format!("http://127.0.0.1:{}/mcp", mcp_port));
        cmd.env("FERRO_MCP_PORT", mcp_port.to_string());
        cmd.env("TERM", "xterm-256color");

        if let Some(dir) = cwd {
            cmd.cwd(dir);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to spawn PTY shell: {}", e))?;

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("Failed to clone PTY reader: {}", e))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("Failed to take PTY writer: {}", e))?;

        push_line(
            &self.lines,
            TerminalLine::plain(
                format!(
                    "[FerroIDE {}] FERRO_MCP_URL=http://127.0.0.1:{}/mcp",
                    self.shell_name, mcp_port
                ),
                AnsiColor::BrightGreen,
            ),
        );

        let lines_bg = Arc::clone(&self.lines);
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            let mut parser = AnsiStreamParser::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buf[..n]);
                        let completed = parser.feed(&chunk);
                        for line in completed {
                            push_line(&lines_bg, line);
                        }
                        if let Some(partial) = parser.snapshot_current() {
                            update_tail_or_push(&lines_bg, partial);
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        self.master = Some(pair.master);
        self.writer = Some(writer);
        self.child = Some(child);
        Ok(())
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        if let Some(m) = &self.master {
            let _ = m.resize(PtySize {
                rows: rows.max(8),
                cols: cols.max(40),
                pixel_width: 0,
                pixel_height: 0,
            });
        }
    }

    pub fn send_command(&mut self, command: &str) -> Result<(), String> {
        let writer = self
            .writer
            .as_mut()
            .ok_or_else(|| "Terminal is not running.".to_string())?;
        let line = format!("{}\r\n", command);
        writer
            .write_all(line.as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|e| format!("PTY write error: {}", e))
    }

    pub fn send_ctrl_c(&mut self) -> Result<(), String> {
        let writer = self
            .writer
            .as_mut()
            .ok_or_else(|| "Terminal is not running.".to_string())?;
        writer
            .write_all(&[0x03])
            .and_then(|_| writer.flush())
            .map_err(|e| format!("PTY Ctrl+C error: {}", e))
    }

    pub fn snapshot_styled_lines(&self) -> Vec<TerminalLine> {
        self.lines
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.lines.lock() {
            g.clear();
        }
    }

    pub fn stop(&mut self) {
        self.writer = None;
        self.master = None;
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
        }
    }
}

impl Drop for EmbeddedTerminal {
    fn drop(&mut self) {
        self.stop();
    }
}

fn push_line(buf: &Arc<Mutex<VecDeque<TerminalLine>>>, line: TerminalLine) {
    if let Ok(mut g) = buf.lock() {
        if g.len() >= MAX_TERM_LINES {
            g.pop_front();
        }
        g.push_back(line);
    }
}

fn update_tail_or_push(buf: &Arc<Mutex<VecDeque<TerminalLine>>>, line: TerminalLine) {
    if let Ok(mut g) = buf.lock() {
        if let Some(last) = g.back_mut() {
            if last.plain_text().len() < 240 && !last.plain_text().starts_with("[FerroIDE") {
                *last = line;
                return;
            }
        }
        if g.len() >= MAX_TERM_LINES {
            g.pop_front();
        }
        g.push_back(line);
    }
}

/// Lightweight ANSI CSI/OSC escape sequence decoder for PTY output.
pub struct AnsiStreamParser {
    fg: AnsiColor,
    bold: bool,
    cur_spans: Vec<StyledSpan>,
    cur_text: String,
    state: ParseState,
    csi_buf: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParseState {
    Normal,
    Esc,
    Csi,
    Osc,
}

impl Default for AnsiStreamParser {
    fn default() -> Self {
        Self::new()
    }
}

impl AnsiStreamParser {
    pub fn new() -> Self {
        Self {
            fg: AnsiColor::Default,
            bold: false,
            cur_spans: Vec::new(),
            cur_text: String::new(),
            state: ParseState::Normal,
            csi_buf: String::new(),
        }
    }

    pub fn feed(&mut self, input: &str) -> Vec<TerminalLine> {
        let mut completed = Vec::new();
        for ch in input.chars() {
            match self.state {
                ParseState::Normal => match ch {
                    '\x1b' => {
                        self.flush_span();
                        self.state = ParseState::Esc;
                    }
                    '\n' => {
                        self.flush_span();
                        let spans = std::mem::take(&mut self.cur_spans);
                        completed.push(TerminalLine { spans });
                    }
                    '\r' => {}
                    '\x07' | '\x08' => {}
                    c if !c.is_control() || c == '\t' => {
                        self.cur_text.push(c);
                    }
                    _ => {}
                },
                ParseState::Esc => match ch {
                    '[' => {
                        self.csi_buf.clear();
                        self.state = ParseState::Csi;
                    }
                    ']' => {
                        self.state = ParseState::Osc;
                    }
                    _ => {
                        self.state = ParseState::Normal;
                    }
                },
                ParseState::Csi => {
                    if ('@'..='~').contains(&ch) {
                        if ch == 'm' {
                            self.apply_sgr(&self.csi_buf.clone());
                        }
                        self.state = ParseState::Normal;
                    } else if self.csi_buf.len() < 64 {
                        self.csi_buf.push(ch);
                    }
                }
                ParseState::Osc => {
                    if ch == '\x07' || ch == '\\' {
                        self.state = ParseState::Normal;
                    }
                }
            }
        }
        completed
    }

    pub fn snapshot_current(&self) -> Option<TerminalLine> {
        if self.cur_spans.is_empty() && self.cur_text.is_empty() {
            return None;
        }
        let mut spans = self.cur_spans.clone();
        if !self.cur_text.is_empty() {
            spans.push(StyledSpan {
                text: self.cur_text.clone(),
                fg: self.fg,
                bold: self.bold,
            });
        }
        Some(TerminalLine { spans })
    }

    fn flush_span(&mut self) {
        if !self.cur_text.is_empty() {
            self.cur_spans.push(StyledSpan {
                text: std::mem::take(&mut self.cur_text),
                fg: self.fg,
                bold: self.bold,
            });
        }
    }

    fn apply_sgr(&mut self, params: &str) {
        if params.is_empty() {
            self.fg = AnsiColor::Default;
            self.bold = false;
            return;
        }
        for tok in params.split(';') {
            match tok.parse::<u16>().unwrap_or(0) {
                0 => {
                    self.fg = AnsiColor::Default;
                    self.bold = false;
                }
                1 => self.bold = true,
                22 => self.bold = false,
                30 => self.fg = AnsiColor::Black,
                31 => self.fg = AnsiColor::Red,
                32 => self.fg = AnsiColor::Green,
                33 => self.fg = AnsiColor::Yellow,
                34 => self.fg = AnsiColor::Blue,
                35 => self.fg = AnsiColor::Magenta,
                36 => self.fg = AnsiColor::Cyan,
                37 => self.fg = AnsiColor::White,
                39 => self.fg = AnsiColor::Default,
                90 => self.fg = AnsiColor::BrightBlack,
                91 => self.fg = AnsiColor::BrightRed,
                92 => self.fg = AnsiColor::BrightGreen,
                93 => self.fg = AnsiColor::BrightYellow,
                94 => self.fg = AnsiColor::BrightBlue,
                95 => self.fg = AnsiColor::BrightMagenta,
                96 => self.fg = AnsiColor::BrightCyan,
                97 => self.fg = AnsiColor::BrightWhite,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_ansi_sgr_colors_and_strips_osc() {
        let mut p = AnsiStreamParser::new();
        let lines = p.feed("\x1b]0;Window Title\x07\x1b[1;32mCompiling\x1b[0m ferro-ide\n");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].plain_text(), "Compiling ferro-ide");
        assert_eq!(lines[0].spans[0].fg, AnsiColor::Green);
        assert!(lines[0].spans[0].bold);
        assert_eq!(lines[0].spans[1].fg, AnsiColor::Default);
    }
}
