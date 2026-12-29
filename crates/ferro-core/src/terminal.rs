use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

const MAX_TERM_LINES: usize = 2000;

/// Lightweight embedded shell/CLI runner inside FerroIDE (runs PowerShell/cmd/sh, AI CLIs like claude/codex/gemini, cargo, ferro, etc.).
pub struct EmbeddedTerminal {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    lines: Arc<Mutex<VecDeque<String>>>,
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
            child: None,
            stdin: None,
            lines: Arc::new(Mutex::new(VecDeque::with_capacity(256))),
            shell_name: if cfg!(target_os = "windows") {
                "PowerShell".to_string()
            } else {
                "sh".to_string()
            },
        }
    }

    pub fn is_running(&self) -> bool {
        self.child.is_some()
    }

    pub fn shell_name(&self) -> &str {
        &self.shell_name
    }

    pub fn start(&mut self, cwd: Option<&Path>, mcp_port: u16) -> Result<(), String> {
        self.stop();

        #[cfg(target_os = "windows")]
        let mut cmd = {
            let mut c = Command::new("powershell.exe");
            c.args(["-NoLogo", "-NoExit", "-Command", "-"]);
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            c.creation_flags(CREATE_NO_WINDOW);
            c
        };

        #[cfg(not(target_os = "windows"))]
        let mut cmd = Command::new("sh");

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("FERRO_MCP_URL", format!("http://127.0.0.1:{}/mcp", mcp_port))
            .env("FERRO_MCP_PORT", mcp_port.to_string());

        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start embedded terminal: {}", e))?;

        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        push_term_line(
            &self.lines,
            format!(
                "[FerroIDE Terminal] {} ready | FERRO_MCP_URL=http://127.0.0.1:{}/mcp",
                self.shell_name, mcp_port
            ),
        );

        let lines_out = Arc::clone(&self.lines);
        thread::spawn(move || {
            if let Some(out) = stdout {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    push_term_line(&lines_out, line);
                }
            }
        });

        let lines_err = Arc::clone(&self.lines);
        thread::spawn(move || {
            if let Some(err) = stderr {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    push_term_line(&lines_err, format!("[err] {}", line));
                }
            }
        });

        self.stdin = stdin;
        self.child = Some(child);
        Ok(())
    }

    pub fn send_command(&mut self, command: &str) -> Result<(), String> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| "Terminal is not running.".to_string())?;
        push_term_line(&self.lines, format!("$ {}", command));
        writeln!(stdin, "{}", command)
            .and_then(|_| stdin.flush())
            .map_err(|e| format!("Terminal write error: {}", e))
    }

    pub fn snapshot_lines(&self) -> Vec<String> {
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
        self.stdin = None;
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for EmbeddedTerminal {
    fn drop(&mut self) {
        self.stop();
    }
}

fn push_term_line(buf: &Arc<Mutex<VecDeque<String>>>, line: String) {
    if let Ok(mut g) = buf.lock() {
        if g.len() >= MAX_TERM_LINES {
            g.pop_front();
        }
        g.push_back(line);
    }
}
