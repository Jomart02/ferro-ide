use crate::diagnostics::{CompilerDiagnostic, DiagnosticSeverity};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Function,
    Method,
    Variable,
    Constant,
    Struct,
    Keyword,
    Macro,
    Header,
    Module,
    Snippet,
}

impl CompletionKind {
    pub fn from_lsp_kind(kind: u64) -> Self {
        match kind {
            2 => Self::Method,
            3 | 4 => Self::Function,
            5 | 6 => Self::Variable,
            7 | 8 | 13 | 22 => Self::Struct,
            9 => Self::Module,
            14 => Self::Keyword,
            15 => Self::Snippet,
            17 | 19 => Self::Header,
            21 => Self::Constant,
            _ => Self::Function,
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Function => "fn",
            Self::Method => "mt",
            Self::Variable => "var",
            Self::Constant => "con",
            Self::Struct => "typ",
            Self::Keyword => "kw",
            Self::Macro => "mac",
            Self::Header => "inc",
            Self::Module => "mod",
            Self::Snippet => "snp",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LspCompletionItem {
    pub label: String,
    pub detail: Option<String>,
    pub insert_text: String,
    pub kind: CompletionKind,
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
        // For C++ / Arduino projects, automatically generate a lightweight `.clangd`
        // config with Arduino core + libraries include paths so clangd understands Arduino.h & .ino!
        if server_name == "clangd" {
            ensure_arduino_clangd_config(root_dir);
        }

        let mut cmd = Command::new(executable);
        if server_name == "clangd" {
            cmd.args(["--background-index", "--header-insertion=never"]);
        }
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
                            "completionItem": {
                                "snippetSupport": false,
                                "documentationFormat": ["plaintext"]
                            }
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
        let uri_path = self.effective_uri_path(path);
        self.send_notification(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": path_to_file_uri(&uri_path),
                    "languageId": language_id,
                    "version": self.doc_version,
                    "text": text
                }
            }),
        )
    }

    pub fn did_change(&mut self, path: &Path, text: &str) -> Result<(), String> {
        self.doc_version += 1;
        let uri_path = self.effective_uri_path(path);
        self.send_notification(
            "textDocument/didChange",
            json!({
                "textDocument": {
                    "uri": path_to_file_uri(&uri_path),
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
        let uri_path = self.effective_uri_path(path);
        self.send_request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": path_to_file_uri(&uri_path) },
                "position": { "line": line, "character": character }
            }),
        )
    }

    /// Maps `.ino` sketches to a virtual `.ino.cpp` URI when talking to `clangd`,
    /// because clangd recognizes `.cpp` natively as C++ even without compile_commands.json.
    fn effective_uri_path(&self, path: &Path) -> PathBuf {
        if self.server_name == "clangd"
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ino"))
        {
            let mut s = path.as_os_str().to_os_string();
            s.push(".cpp");
            return PathBuf::from(s);
        }
        path.to_path_buf()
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

/// Discovers installed Arduino core & library include directories and writes a `.clangd`
/// config file (only if one does not already exist) so `clangd` resolves `#include <Arduino.h>`
/// and user libraries out of the box.
pub fn ensure_arduino_clangd_config(project_dir: &Path) {
    let clangd_file = project_dir.join(".clangd");
    if clangd_file.exists() {
        return;
    }

    let mut include_dirs = Vec::new();
    for dir in discover_arduino_include_dirs() {
        let cleaned = dir.display().to_string().replace('\\', "/");
        if !include_dirs.contains(&cleaned) {
            include_dirs.push(cleaned);
        }
    }
    if include_dirs.is_empty() {
        return;
    }

    let mut yaml = String::from("# Auto-generated by FerroIDE for Arduino C++ IntelliSense\nCompileFlags:\n  Add:\n    - \"-xc++\"\n    - \"-std=gnu++17\"\n    - \"-DARDUINO=10819\"\n    - \"-DF_CPU=16000000L\"\n");
    for inc in include_dirs.iter().take(24) {
        yaml.push_str(&format!("    - \"-I{}\"\n", inc));
    }
    let _ = std::fs::write(clangd_file, yaml);
}

/// Scans standard Arduino15 core & user library folders for C/C++ header directories.
pub fn discover_arduino_include_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    let mut arduino15_roots = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        arduino15_roots.push(PathBuf::from(local).join("Arduino15"));
    }
    if let Some(home) = dirs::home_dir() {
        arduino15_roots.push(home.join(".arduino15"));
        arduino15_roots.push(home.join("Documents").join("Arduino"));
        arduino15_roots.push(home.join("Arduino"));
    }

    // 1. Arduino AVR / SAMD / RP2040 cores & standard variants
    for root in &arduino15_roots {
        let avr_hw = root.join("packages").join("arduino").join("hardware").join("avr");
        if let Ok(entries) = std::fs::read_dir(&avr_hw) {
            if let Some(ver_dir) = entries.flatten().map(|e| e.path()).find(|p| p.is_dir()) {
                let core = ver_dir.join("cores").join("arduino");
                let variant = ver_dir.join("variants").join("standard");
                if core.is_dir() {
                    dirs.push(core);
                }
                if variant.is_dir() {
                    dirs.push(variant);
                }
                let bundled_libs = ver_dir.join("libraries");
                collect_library_src_dirs(&bundled_libs, &mut dirs, 8);
            }
        }
        // User libraries directory
        let user_libs = root.join("libraries");
        collect_library_src_dirs(&user_libs, &mut dirs, 16);
    }

    dirs
}

fn collect_library_src_dirs(libs_root: &Path, out: &mut Vec<PathBuf>, max_count: usize) {
    let Ok(entries) = std::fs::read_dir(libs_root) else {
        return;
    };
    let mut added = 0usize;
    for entry in entries.flatten() {
        if added >= max_count {
            break;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let src = path.join("src");
        if src.is_dir() {
            out.push(src);
            added += 1;
        } else {
            out.push(path);
            added += 1;
        }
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
            let raw_file = file_uri_to_path_string(uri);
            // Map virtual `.ino.cpp` back to `.ino`
            let file = raw_file
                .strip_suffix(".ino.cpp")
                .map(|stem| format!("{}.ino", stem))
                .unwrap_or(raw_file);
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
            for item in arr.iter().take(40) {
                if let Some(label) = item.get("label").and_then(|v| v.as_str()) {
                    let detail = item
                        .get("detail")
                        .and_then(|v| v.as_str())
                        .map(ToOwned::to_owned);
                    let insert_text = item
                        .get("insertText")
                        .and_then(|v| v.as_str())
                        .or_else(|| {
                            item.get("textEdit")
                                .and_then(|te| te.get("newText"))
                                .and_then(|v| v.as_str())
                        })
                        .unwrap_or(label)
                        .trim_start()
                        .to_string();
                    let kind = item
                        .get("kind")
                        .and_then(|v| v.as_u64())
                        .map(CompletionKind::from_lsp_kind)
                        .unwrap_or(CompletionKind::Function);
                    comps.push(LspCompletionItem {
                        label: label.trim_start().to_string(),
                        detail,
                        insert_text,
                        kind,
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
    let stripped = uri
        .strip_prefix("file:///")
        .or_else(|| uri.strip_prefix("file://"))
        .unwrap_or(uri);
    PathBuf::from(stripped).display().to_string()
}
