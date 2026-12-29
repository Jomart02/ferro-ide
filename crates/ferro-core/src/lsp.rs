use crate::diagnostics::{CompilerDiagnostic, DiagnosticSeverity};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread;

#[derive(Debug, Clone)]
pub struct LspCompletionItem {
    pub label: String,
    pub detail: Option<String>,
    pub insert_text: String,
}

#[derive(Debug, Clone)]
pub enum LspEvent {
    Ready(String),
    Diagnostics {
        file: String,
        items: Vec<CompilerDiagnostic>,
    },
    Completions(Vec<LspCompletionItem>),
    Log(String),
}

/// Minimal, ultra-fast JSON-RPC 2.0 LSP client for `rust-analyzer` and `clangd`.
pub struct LspClient {
    server_name: String,
    child: Child,
    stdin: ChildStdin,
    next_id: i64,
    doc_version: i64,
    rx: mpsc::Receiver<LspEvent>,
}

impl LspClient {
    pub fn start(
        server_name: &str,
        executable: &Path,
        root_dir: &Path,
    ) -> Result<Self, String> {
        let mut cmd = Command::new(executable);
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .current_dir(root_dir);

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start {}: {}", server_name, e))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to open LSP stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to open LSP stdout".to_string())?;

        let (tx, rx) = mpsc::channel();
        let name_owned = server_name.to_string();

        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Some(msg) = read_lsp_message(&mut reader) {
                handle_server_message(&msg, &name_owned, &tx);
            }
        });

        let mut client = Self {
            server_name: server_name.to_string(),
            child,
            stdin,
            next_id: 1,
            doc_version: 1,
            rx,
        };

        let root_uri = path_to_file_uri(root_dir);
        client.send_request(
            "initialize",
            json!({
                "processId": std::process::id(),
                "rootUri": root_uri,
                "capabilities": {
                    "textDocument": {
                        "completion": {
                            "completionItem": { "snippetSupport": false }
                        },
                        "publishDiagnostics": {}
                    }
                }
            }),
        )?;
        client.send_notification("initialized", json!({}))?;

        Ok(client)
    }

    pub fn server_name(&self) -> &str {
        &self.server_name
    }

    pub fn poll_events(&self) -> Vec<LspEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn did_open(&mut self, path: &Path, language_id: &str, text: &str) -> Result<(), String> {
        self.doc_version += 1;
        self.send_notification(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": path_to_file_uri(path),
                    "languageId": language_id,
                    "version": self.doc_version,
                    "text": text
                }
            }),
        )
    }

    pub fn did_change(&mut self, path: &Path, text: &str) -> Result<(), String> {
        self.doc_version += 1;
        self.send_notification(
            "textDocument/didChange",
            json!({
                "textDocument": {
                    "uri": path_to_file_uri(path),
                    "version": self.doc_version
                },
                "contentChanges": [{ "text": text }]
            }),
        )
    }

    pub fn request_completion(
        &mut self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<(), String> {
        self.send_request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": path_to_file_uri(path) },
                "position": { "line": line, "character": character }
            }),
        )
    }

    fn send_request(&mut self, method: &str, params: Value) -> Result<(), String> {
        let id = self.next_id;
        self.next_id += 1;
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        self.write_frame(&payload)
    }

    fn send_notification(&mut self, method: &str, params: Value) -> Result<(), String> {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });
        self.write_frame(&payload)
    }

    fn write_frame(&mut self, value: &Value) -> Result<(), String> {
        let body = serde_json::to_string(value).map_err(|e| e.to_string())?;
        let header = format!("Content-Length: {}\r\n\r\n", body.len());
        self.stdin
            .write_all(header.as_bytes())
            .and_then(|_| self.stdin.write_all(body.as_bytes()))
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("LSP write failed: {}", e))
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        let _ = self.send_notification("exit", json!({}));
        let _ = self.child.kill();
    }
}

fn read_lsp_message<R: BufRead>(reader: &mut R) -> Option<Value> {
    let mut content_length: usize = 0;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).ok()?;
        if n == 0 {
            return None;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(len_str) = trimmed
            .strip_prefix("Content-Length:")
            .or_else(|| trimmed.strip_prefix("content-length:"))
        {
            content_length = len_str.trim().parse().unwrap_or(0);
        }
    }
    if content_length == 0 {
        return None;
    }
    let mut body = vec![0u8; content_length];
    reader.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn handle_server_message(msg: &Value, server_name: &str, tx: &mpsc::Sender<LspEvent>) {
    // Initialize response (id == 1)
    if msg.get("id").and_then(|v| v.as_i64()) == Some(1) && msg.get("result").is_some() {
        let _ = tx.send(LspEvent::Ready(server_name.to_string()));
        return;
    }

    // Diagnostics notification
    if msg.get("method").and_then(|v| v.as_str()) == Some("textDocument/publishDiagnostics") {
        if let Some(params) = msg.get("params") {
            let uri = params
                .get("uri")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let file = file_uri_to_path_string(uri);
            let mut items = Vec::new();
            if let Some(diags) = params.get("diagnostics").and_then(|v| v.as_array()) {
                for d in diags {
                    let sev = match d.get("severity").and_then(|v| v.as_i64()).unwrap_or(1) {
                        1 => DiagnosticSeverity::Error,
                        2 => DiagnosticSeverity::Warning,
                        _ => DiagnosticSeverity::Info,
                    };
                    let start = d.get("range").and_then(|r| r.get("start"));
                    let line = start
                        .and_then(|s| s.get("line"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize
                        + 1;
                    let col = start
                        .and_then(|s| s.get("character"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize
                        + 1;
                    let message = d
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    items.push(CompilerDiagnostic {
                        severity: sev,
                        file: file.clone(),
                        line,
                        column: col,
                        message,
                    });
                }
            }
            let _ = tx.send(LspEvent::Diagnostics { file, items });
        }
        return;
    }

    // Completion response
    if let Some(result) = msg.get("result") {
        let list = result
            .as_array()
            .or_else(|| result.get("items").and_then(|v| v.as_array()));
        if let Some(arr) = list {
            let mut comps = Vec::new();
            for item in arr.iter().take(25) {
                if let Some(label) = item.get("label").and_then(|v| v.as_str()) {
                    let detail = item
                        .get("detail")
                        .and_then(|v| v.as_str())
                        .map(ToOwned::to_owned);
                    let insert_text = item
                        .get("insertText")
                        .and_then(|v| v.as_str())
                        .unwrap_or(label)
                        .to_string();
                    comps.push(LspCompletionItem {
                        label: label.to_string(),
                        detail,
                        insert_text,
                    });
                }
            }
            if !comps.is_empty() {
                let _ = tx.send(LspEvent::Completions(comps));
            }
        }
    }
}

pub fn path_to_file_uri(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = abs.display().to_string();
    let cleaned = s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/");
    if cleaned.starts_with('/') {
        format!("file://{}", cleaned)
    } else {
        format!("file:///{}", cleaned)
    }
}

fn file_uri_to_path_string(uri: &str) -> String {
    let stripped = uri.strip_prefix("file:///").or_else(|| uri.strip_prefix("file://")).unwrap_or(uri);
    PathBuf::from(stripped).display().to_string()
}
