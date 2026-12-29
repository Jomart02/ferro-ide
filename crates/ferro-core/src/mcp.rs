use crate::board::board_catalog;
use crate::builder::{spawn_build_or_flash, BuildRequest};
use crate::device::{DetectedDevice, DeviceScanner};
use crate::diagnostics::CompilerDiagnostic;
use crate::packages::{search_arduino_libs, search_rust_crates};
use crate::project::{ProjectLanguage, RunnerEvent};
use crate::serial::{LineEnding, SerialEntry, SerialMonitor};
use crate::toolchain::{ToolKind, ToolchainScanner};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const DEFAULT_MCP_PORT: u16 = 43117;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenTabSummary {
    pub title: String,
    pub path: Option<String>,
    pub language: ProjectLanguage,
    pub dirty: bool,
    pub line_count: usize,
    pub is_active: bool,
}

/// Live snapshot of everything the human currently sees and works on in FerroIDE.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IdeLiveState {
    pub project_dir: Option<String>,
    pub selected_board_id: String,
    pub selected_port: String,
    pub active_language: String,
    pub ui_language: String,
    pub active_theme: String,
    pub open_tabs: Vec<OpenTabSummary>,
    pub active_file_title: String,
    pub active_file_path: Option<String>,
    pub active_code: String,
    pub detected_devices: Vec<DetectedDevice>,
    pub serial_connected: bool,
    pub serial_port: Option<String>,
    pub serial_baud: u32,
    pub serial_recent_lines: Vec<SerialSnapshotLine>,
    pub plotter_latest: HashMap<String, Vec<f64>>,
    pub diagnostics: Vec<CompilerDiagnostic>,
    pub build_state: String,
    pub build_recent_logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerialSnapshotLine {
    pub timestamp: String,
    pub direction: String,
    pub text: String,
}

impl From<&SerialEntry> for SerialSnapshotLine {
    fn from(e: &SerialEntry) -> Self {
        Self {
            timestamp: e.timestamp.clone(),
            direction: format!("{:?}", e.direction),
            text: e.text.clone(),
        }
    }
}

/// Commands an AI agent (via MCP) can dispatch directly into the live FerroIDE window.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IdeCommand {
    WriteCode {
        content: String,
        save: bool,
    },
    OpenFile {
        path: String,
    },
    SelectBoardAndPort {
        board_id: Option<String>,
        port: Option<String>,
    },
    Verify,
    Upload,
    SerialConnect {
        port: String,
        baud: u32,
    },
    SerialDisconnect,
    SerialSend {
        text: String,
        line_ending: String,
    },
    InstallArduinoLib {
        name: String,
    },
    AddRustCrate {
        name: String,
        version: Option<String>,
    },
    SwitchTheme {
        theme_id: String,
    },
}

/// In-process HTTP + MCP JSON-RPC bridge embedded inside `ferro-ide` so AI tools share the live IDE state.
pub struct McpBridgeServer {
    port: u16,
    running: Arc<AtomicBool>,
    state: Arc<Mutex<IdeLiveState>>,
    cmd_rx: mpsc::Receiver<IdeCommand>,
    pub active_clients_hits: Arc<std::sync::atomic::AtomicU64>,
}

impl McpBridgeServer {
    pub fn start(port: u16) -> Result<Self, String> {
        let addr = format!("127.0.0.1:{}", port);
        let listener = TcpListener::bind(&addr)
            .map_err(|e| format!("Cannot bind MCP bridge on {}: {}", addr, e))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("Cannot set nonblocking: {}", e))?;

        let running = Arc::new(AtomicBool::new(true));
        let state = Arc::new(Mutex::new(IdeLiveState::default()));
        let hits = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let (cmd_tx, cmd_rx) = mpsc::channel();

        let running_bg = Arc::clone(&running);
        let state_bg = Arc::clone(&state);
        let hits_bg = Arc::clone(&hits);

        thread::spawn(move || {
            while running_bg.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let st = Arc::clone(&state_bg);
                        let tx = cmd_tx.clone();
                        let h = Arc::clone(&hits_bg);
                        thread::spawn(move || {
                            handle_http_connection(stream, st, tx, h);
                        });
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => {
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        });

        Ok(Self {
            port,
            running,
            state,
            cmd_rx,
            active_clients_hits: hits,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn endpoint_url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.port)
    }

    pub fn update_state(&self, snapshot: IdeLiveState) {
        if let Ok(mut g) = self.state.lock() {
            *g = snapshot;
        }
    }

    pub fn poll_commands(&self) -> Vec<IdeCommand> {
        let mut out = Vec::new();
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            out.push(cmd);
        }
        out
    }

    pub fn request_count(&self) -> u64 {
        self.active_clients_hits.load(Ordering::Relaxed)
    }
}

impl Drop for McpBridgeServer {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

fn handle_http_connection(
    mut stream: TcpStream,
    state: Arc<Mutex<IdeLiveState>>,
    cmd_tx: mpsc::Sender<IdeCommand>,
    hits: Arc<std::sync::atomic::AtomicU64>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let path = parts[1];

    let mut content_length = 0usize;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = header.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("Content-Length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        return;
    }

    hits.fetch_add(1, Ordering::Relaxed);

    let (status, resp_json) = match (method, path) {
        ("GET", "/health") => (
            "200 OK",
            json!({
                "status": "ok",
                "app": "FerroIDE",
                "version": env!("CARGO_PKG_VERSION"),
                "protocol": "MCP 2024-11-05"
            }),
        ),
        ("GET", "/state") => {
            let snap = state.lock().map(|g| g.clone()).unwrap_or_default();
            ("200 OK", serde_json::to_value(snap).unwrap_or(json!({})))
        }
        ("POST", "/mcp") => {
            match serde_json::from_slice::<Value>(&body) {
                Ok(rpc) => {
                    let resp = handle_mcp_rpc(&rpc, Some(&state), Some(&cmd_tx));
                    ("200 OK", resp)
                }
                Err(e) => (
                    "400 Bad Request",
                    json!({
                        "jsonrpc": "2.0",
                        "id": null,
                        "error": { "code": -32700, "message": format!("Parse error: {}", e) }
                    }),
                ),
            }
        }
        ("OPTIONS", _) => ("204 No Content", Value::Null),
        _ => ("404 Not Found", json!({ "error": "Not found" })),
    };

    let body_str = if resp_json.is_null() {
        String::new()
    } else {
        serde_json::to_string(&resp_json).unwrap_or_else(|_| "{}".into())
    };

    let response = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        body_str.len(),
        body_str
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

/// Generate a ready-to-paste `mcpServers` JSON snippet for Antigravity, Claude Desktop, Cursor, Codex, etc.
pub fn generate_mcp_client_config(ferro_cli_path: &str, bridge_port: u16) -> String {
    let cfg = json!({
        "mcpServers": {
            "ferro-ide": {
                "command": ferro_cli_path,
                "args": ["mcp", "--bridge-port", bridge_port.to_string()],
                "env": {
                    "FERRO_MCP_PORT": bridge_port.to_string()
                }
            }
        }
    });
    serde_json::to_string_pretty(&cfg).unwrap_or_default()
}

/// Run an MCP JSON-RPC 2.0 server over stdio (`ferro mcp`).
/// If the live `ferro-ide` GUI bridge is running on `127.0.0.1:<bridge_port>`, requests are proxied
/// directly to the live IDE so AI sees and controls the exact same session as the human!
/// Otherwise, executes directly in headless mode via `ferro-core`.
pub fn run_stdio_mcp_server(bridge_port: u16) {
    let bridge_url = format!("http://127.0.0.1:{}/mcp", bridge_port);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut reader = BufReader::new(stdin.lock());

    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Support both newline-delimited JSON-RPC (standard MCP stdio) and Content-Length framing
        let (raw_msg, use_content_length) = if let Some(len_str) = trimmed
            .strip_prefix("Content-Length:")
            .or_else(|| trimmed.strip_prefix("content-length:"))
        {
            let content_len = len_str.trim().parse::<usize>().unwrap_or(0);
            // Consume remaining headers until blank line
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                    break;
                }
            }
            let mut buf = vec![0u8; content_len];
            if reader.read_exact(&mut buf).is_err() {
                break;
            }
            (String::from_utf8_lossy(&buf).into_owned(), true)
        } else {
            (trimmed.to_string(), false)
        };

        let Ok(rpc) = serde_json::from_str::<Value>(&raw_msg) else {
            continue;
        };

        // Notifications (no id) require no response
        if rpc.get("id").is_none() {
            continue;
        }

        // Try live IDE bridge first; fallback to headless local execution
        let response = proxy_to_live_bridge(&bridge_url, &rpc)
            .unwrap_or_else(|| handle_mcp_rpc(&rpc, None, None));

        let resp_str = serde_json::to_string(&response).unwrap_or_else(|_| "{}".into());
        if use_content_length {
            let _ = write!(stdout, "Content-Length: {}\r\n\r\n{}", resp_str.len(), resp_str);
        } else {
            let _ = writeln!(stdout, "{}", resp_str);
        }
        let _ = stdout.flush();
    }
}

fn proxy_to_live_bridge(url: &str, rpc: &Value) -> Option<Value> {
    let resp = ureq::post(url)
        .timeout(Duration::from_secs(3))
        .send_json(rpc.clone())
        .ok()?;
    resp.into_json::<Value>().ok()
}

pub fn mcp_tool_definitions() -> Value {
    json!([
        {
            "name": "get_ide_state",
            "description": "Inspect everything the human currently sees in FerroIDE: open tabs, active code, selected board, COM port, connected Arduino/Raspberry Pi devices, Serial status, Plotter values, compiler/LSP diagnostics and recent build logs.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "scan_devices",
            "description": "Scan all connected Arduino, Raspberry Pi Pico/Pico 2, ESP32, STM32 devices (COM ports with USB VID:PID and BOOTSEL UF2 drives).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "list_boards",
            "description": "List all supported boards with their IDs, MCUs, Rust targets, Arduino FQBNs, and flash methods.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "doctor",
            "description": "Check installed embedded toolchains (rustc, cargo, rustup targets, arduino-cli, avrdude, probe-rs, clangd, rust-analyzer).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "read_active_code",
            "description": "Read the exact source code currently open in FerroIDE's active editor tab (including unsaved edits).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "write_code",
            "description": "Update the source code in FerroIDE's active editor tab in real time so the human immediately sees the changes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "content": { "type": "string", "description": "Full source code to write into the active tab" },
                    "save": { "type": "boolean", "description": "Also save to disk if file has a path", "default": true }
                },
                "required": ["content"]
            }
        },
        {
            "name": "select_board_and_port",
            "description": "Select the target microcontroller board and/or COM port in FerroIDE.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "board_id": { "type": "string", "description": "Board ID such as arduino-uno-r3, rpi-pico, rpi-pico-2, esp32-devkit" },
                    "port": { "type": "string", "description": "Serial COM port such as COM3 or /dev/ttyUSB0" }
                }
            }
        },
        {
            "name": "verify_project",
            "description": "Compile/verify the current C++ (arduino-cli) or Rust (cargo) project without flashing.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": { "type": "string", "description": "Optional project directory (used in headless CLI mode)" },
                    "board_id": { "type": "string", "description": "Optional board ID (used in headless CLI mode)" }
                }
            }
        },
        {
            "name": "flash_device",
            "description": "Compile and flash firmware onto the selected Arduino or Raspberry Pi device (auto-releases and reconnects Serial Monitor).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": { "type": "string", "description": "Optional project directory (headless mode)" },
                    "board_id": { "type": "string", "description": "Optional board ID (headless mode)" },
                    "port": { "type": "string", "description": "Optional COM port (headless mode)" }
                }
            }
        },
        {
            "name": "read_serial_output",
            "description": "Read recent live Serial Monitor console lines and latest Serial Plotter sensor channels from the connected microcontroller.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "last_n": { "type": "integer", "description": "Number of recent lines to return (default 50)" }
                }
            }
        },
        {
            "name": "send_serial",
            "description": "Connect to a COM port (if not connected) and send a text command to the microcontroller.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "Text payload to send" },
                    "port": { "type": "string", "description": "Optional COM port" },
                    "baud": { "type": "integer", "description": "Optional baud rate (default 115200)" },
                    "line_ending": { "type": "string", "enum": ["lf", "crlf", "cr", "none"], "default": "lf" }
                },
                "required": ["text"]
            }
        },
        {
            "name": "search_libraries",
            "description": "Search C++ Arduino libraries (arduino-cli) or Rust crates (crates.io).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ecosystem": { "type": "string", "enum": ["cpp", "rust"] },
                    "query": { "type": "string" }
                },
                "required": ["ecosystem", "query"]
            }
        },
        {
            "name": "install_library",
            "description": "Install an Arduino C++ library or add a Rust crate to the open project.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ecosystem": { "type": "string", "enum": ["cpp", "rust"] },
                    "name": { "type": "string" },
                    "version": { "type": "string" }
                },
                "required": ["ecosystem", "name"]
            }
        },
        {
            "name": "get_diagnostics",
            "description": "Get all current compiler and LSP errors/warnings with file paths and line numbers.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "bridge_cpp_to_rust",
            "description": "Bridge a C/C++ or Arduino library (directory or .zip archive) into a Rust project by generating c_libs/, build.rs (cc), Cargo.toml [build-dependencies], Arduino.h shim (if needed), and src/ffi/<lib>.rs bindings.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source_path": { "type": "string", "description": "Path to C/C++ library folder or .zip archive" },
                    "rust_project_dir": { "type": "string", "description": "Path to Rust project directory containing Cargo.toml" },
                    "lib_name": { "type": "string", "description": "Optional library name" }
                },
                "required": ["source_path", "rust_project_dir"]
            }
        }
    ])
}

pub fn handle_mcp_rpc(
    rpc: &Value,
    live_state: Option<&Arc<Mutex<IdeLiveState>>>,
    cmd_tx: Option<&mpsc::Sender<IdeCommand>>,
) -> Value {
    let id = rpc.get("id").cloned().unwrap_or(Value::Null);
    let method = rpc.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = rpc.get("params").cloned().unwrap_or(json!({}));

    match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false }
                },
                "serverInfo": {
                    "name": "ferro-ide-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": mcp_tool_definitions() }
        }),
        "resources/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "resources": [
                    {
                        "uri": "ferro://state",
                        "name": "Live FerroIDE State",
                        "description": "Complete live snapshot of open editor, hardware, serial, plotter, and diagnostics",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "ferro://editor/active",
                        "name": "Active Editor Buffer",
                        "description": "Source code currently visible in the user's editor",
                        "mimeType": "text/plain"
                    },
                    {
                        "uri": "ferro://serial/log",
                        "name": "Live Serial Monitor Log",
                        "description": "Recent serial output from the connected microcontroller",
                        "mimeType": "text/plain"
                    },
                    {
                        "uri": "ferro://build/log",
                        "name": "Build & Flash Output",
                        "description": "Recent compiler and flasher output lines",
                        "mimeType": "text/plain"
                    }
                ]
            }
        }),
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            let snap = live_state
                .and_then(|s| s.lock().ok().map(|g| g.clone()))
                .unwrap_or_default();
            let text = match uri {
                "ferro://state" => serde_json::to_string_pretty(&snap).unwrap_or_default(),
                "ferro://editor/active" => snap.active_code,
                "ferro://serial/log" => snap
                    .serial_recent_lines
                    .iter()
                    .map(|l| format!("[{}] {}: {}", l.timestamp, l.direction, l.text))
                    .collect::<Vec<_>>()
                    .join("\n"),
                "ferro://build/log" => snap.build_recent_logs.join("\n"),
                _ => format!("Unknown resource URI: {}", uri),
            };
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "contents": [{ "uri": uri, "mimeType": "text/plain", "text": text }]
                }
            })
        }
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let (text, is_error) = execute_mcp_tool(name, &args, live_state, cmd_tx);
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [{ "type": "text", "text": text }],
                    "isError": is_error
                }
            })
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {}", method) }
        }),
    }
}

fn execute_mcp_tool(
    name: &str,
    args: &Value,
    live_state: Option<&Arc<Mutex<IdeLiveState>>>,
    cmd_tx: Option<&mpsc::Sender<IdeCommand>>,
) -> (String, bool) {
    match name {
        "get_ide_state" => {
            if let Some(st) = live_state.and_then(|s| s.lock().ok()) {
                (
                    serde_json::to_string_pretty(&*st).unwrap_or_else(|_| "{}".into()),
                    false,
                )
            } else {
                let fallback = json!({
                    "mode": "headless-cli",
                    "note": "FerroIDE GUI is not running; returning live hardware scan.",
                    "detected_devices": DeviceScanner::scan_all()
                });
                (serde_json::to_string_pretty(&fallback).unwrap_or_default(), false)
            }
        }
        "scan_devices" => {
            let devs = DeviceScanner::scan_all();
            (serde_json::to_string_pretty(&devs).unwrap_or_else(|_| "[]".into()), false)
        }
        "list_boards" => {
            let list: Vec<Value> = board_catalog()
                .iter()
                .map(|b| {
                    json!({
                        "id": b.id,
                        "name": b.name,
                        "family": b.family.to_string(),
                        "mcu": b.mcu,
                        "arduino_fqbn": b.arduino_fqbn,
                        "rust_target": b.rust_target,
                        "flash_method": b.flash_method.to_string(),
                        "default_baud": b.default_baud
                    })
                })
                .collect();
            (serde_json::to_string_pretty(&list).unwrap_or_default(), false)
        }
        "doctor" => {
            let report = ToolchainScanner::scan();
            (serde_json::to_string_pretty(&report).unwrap_or_default(), false)
        }
        "read_active_code" => {
            if let Some(st) = live_state.and_then(|s| s.lock().ok()) {
                let out = json!({
                    "title": st.active_file_title,
                    "path": st.active_file_path,
                    "language": st.active_language,
                    "code": st.active_code
                });
                (serde_json::to_string_pretty(&out).unwrap_or_default(), false)
            } else {
                ("FerroIDE GUI is not running (headless mode).".into(), true)
            }
        }
        "write_code" => {
            let Some(content) = args.get("content").and_then(|v| v.as_str()) else {
                return ("Missing required argument `content`.".into(), true);
            };
            let save = args.get("save").and_then(|v| v.as_bool()).unwrap_or(true);
            if let Some(tx) = cmd_tx {
                let _ = tx.send(IdeCommand::WriteCode {
                    content: content.to_string(),
                    save,
                });
                ("Updated active code buffer in FerroIDE live.".into(), false)
            } else {
                ("FerroIDE GUI is not running; edit files directly on disk in headless mode.".into(), true)
            }
        }
        "select_board_and_port" => {
            let board_id = args.get("board_id").and_then(|v| v.as_str()).map(ToOwned::to_owned);
            let port = args.get("port").and_then(|v| v.as_str()).map(ToOwned::to_owned);
            if let Some(tx) = cmd_tx {
                let _ = tx.send(IdeCommand::SelectBoardAndPort { board_id, port });
                ("Updated selected board/port in FerroIDE.".into(), false)
            } else {
                ("FerroIDE GUI is not running.".into(), true)
            }
        }
        "verify_project" | "flash_device" => {
            let upload = name == "flash_device";
            if let Some(tx) = cmd_tx {
                let _ = tx.send(if upload { IdeCommand::Upload } else { IdeCommand::Verify });
                (
                    format!(
                        "Triggered {} in live FerroIDE. Call `get_ide_state` or `get_diagnostics` to inspect build results.",
                        if upload { "Upload / Flash" } else { "Verify" }
                    ),
                    false,
                )
            } else {
                // Headless CLI build/flash
                let Some(dir) = args.get("project_dir").and_then(|v| v.as_str()) else {
                    return ("Headless mode requires `project_dir`.".into(), true);
                };
                let proj = PathBuf::from(dir);
                let language = if proj.join("Cargo.toml").is_file() {
                    ProjectLanguage::Rust
                } else {
                    ProjectLanguage::Cpp
                };
                let board_id = args
                    .get("board_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("arduino-uno-r3")
                    .to_string();
                let port = args.get("port").and_then(|v| v.as_str()).map(ToOwned::to_owned);
                let req = BuildRequest {
                    language,
                    board_id,
                    custom_fqbn: None,
                    custom_rust_target: None,
                    project_dir: proj,
                    port,
                    uf2_drive: None,
                    upload,
                    pre_hook: None,
                    post_hook: None,
                };
                let rx = spawn_build_or_flash(req, ToolchainScanner::scan());
                let mut log = Vec::new();
                let mut ok = false;
                while let Ok(ev) = rx.recv() {
                    match ev {
                        RunnerEvent::Started(s) => log.push(format!("> {}", s)),
                        RunnerEvent::Stdout(s) | RunnerEvent::Stderr(s) => log.push(s),
                        RunnerEvent::Error(s) => log.push(format!("ERROR: {}", s)),
                        RunnerEvent::Finished { success, .. } => {
                            ok = success;
                            break;
                        }
                    }
                }
                (log.join("\n"), !ok)
            }
        }
        "read_serial_output" => {
            let last_n = args.get("last_n").and_then(|v| v.as_u64()).unwrap_or(50) as usize;
            if let Some(st) = live_state.and_then(|s| s.lock().ok()) {
                let start = st.serial_recent_lines.len().saturating_sub(last_n);
                let out = json!({
                    "connected": st.serial_connected,
                    "port": st.serial_port,
                    "baud": st.serial_baud,
                    "lines": &st.serial_recent_lines[start..],
                    "plotter_latest": st.plotter_latest
                });
                (serde_json::to_string_pretty(&out).unwrap_or_default(), false)
            } else {
                ("FerroIDE GUI is not running.".into(), true)
            }
        }
        "send_serial" => {
            let Some(text) = args.get("text").and_then(|v| v.as_str()) else {
                return ("Missing `text`.".into(), true);
            };
            let ending = args
                .get("line_ending")
                .and_then(|v| v.as_str())
                .unwrap_or("lf")
                .to_string();
            let port = args.get("port").and_then(|v| v.as_str()).map(ToOwned::to_owned);
            let baud = args.get("baud").and_then(|v| v.as_u64()).unwrap_or(115200) as u32;

            if let Some(tx) = cmd_tx {
                if let Some(p) = port {
                    let _ = tx.send(IdeCommand::SerialConnect { port: p, baud });
                }
                let _ = tx.send(IdeCommand::SerialSend {
                    text: text.to_string(),
                    line_ending: ending,
                });
                ("Sent serial message via live FerroIDE Serial Monitor.".into(), false)
            } else if let Some(p) = port {
                let mut mon = SerialMonitor::new();
                if let Err(e) = mon.connect(&p, baud) {
                    return (e.to_string(), true);
                }
                let le = match ending.as_str() {
                    "crlf" => LineEnding::CrLf,
                    "cr" => LineEnding::Cr,
                    "none" => LineEnding::None,
                    _ => LineEnding::Lf,
                };
                if let Err(e) = mon.send_text(text, le) {
                    return (e.to_string(), true);
                }
                thread::sleep(Duration::from_millis(200));
                let logs = mon.snapshot_logs();
                let summary: Vec<String> = logs.into_iter().map(|l| l.text).collect();
                (summary.join("\n"), false)
            } else {
                ("Specify `port` in headless mode or launch FerroIDE GUI.".into(), true)
            }
        }
        "search_libraries" => {
            let eco = args.get("ecosystem").and_then(|v| v.as_str()).unwrap_or("rust");
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let res = match eco {
                "cpp" => {
                    let tc = ToolchainScanner::scan();
                    match tc.path_of(ToolKind::ArduinoCli) {
                        Some(cli) => search_arduino_libs(cli, q),
                        None => Err("arduino-cli not found".into()),
                    }
                }
                _ => search_rust_crates(q),
            };
            match res {
                Ok(items) => (serde_json::to_string_pretty(&items).unwrap_or_default(), false),
                Err(e) => (e, true),
            }
        }
        "install_library" => {
            let eco = args.get("ecosystem").and_then(|v| v.as_str()).unwrap_or("rust");
            let Some(lib_name) = args.get("name").and_then(|v| v.as_str()) else {
                return ("Missing `name`.".into(), true);
            };
            let version = args.get("version").and_then(|v| v.as_str()).map(ToOwned::to_owned);
            if let Some(tx) = cmd_tx {
                if eco == "cpp" {
                    let _ = tx.send(IdeCommand::InstallArduinoLib {
                        name: lib_name.to_string(),
                    });
                } else {
                    let _ = tx.send(IdeCommand::AddRustCrate {
                        name: lib_name.to_string(),
                        version,
                    });
                }
                (format!("Installing {} ({}) in FerroIDE...", lib_name, eco), false)
            } else {
                ("Open FerroIDE GUI to install into the active project.".into(), true)
            }
        }
        "get_diagnostics" => {
            if let Some(st) = live_state.and_then(|s| s.lock().ok()) {
                (serde_json::to_string_pretty(&st.diagnostics).unwrap_or_default(), false)
            } else {
                ("[]".into(), false)
            }
        }
        "bridge_cpp_to_rust" => {
            let Some(src) = args.get("source_path").and_then(|v| v.as_str()) else {
                return ("Missing `source_path`.".into(), true);
            };
            let Some(proj) = args.get("rust_project_dir").and_then(|v| v.as_str()) else {
                return ("Missing `rust_project_dir`.".into(), true);
            };
            let src_path = PathBuf::from(src);
            let proj_path = PathBuf::from(proj);
            let res = if src_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
            {
                crate::ffi_bridge::bridge_cpp_zip_to_rust(&src_path, &proj_path)
            } else {
                let name = args
                    .get("lib_name")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| {
                        src_path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "c_lib".into())
                    });
                crate::ffi_bridge::bridge_cpp_dir_to_rust(&src_path, &name, &proj_path)
            };
            match res {
                Ok(r) => (serde_json::to_string_pretty(&r).unwrap_or_default(), false),
                Err(e) => (e, true),
            }
        }
        _ => (format!("Unknown tool: {}", name), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_tools_list_work() {
        let init = handle_mcp_rpc(&json!({"jsonrpc":"2.0","id":1,"method":"initialize"}), None, None);
        assert_eq!(init["result"]["serverInfo"]["name"], "ferro-ide-mcp");

        let tools = handle_mcp_rpc(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}), None, None);
        let arr = tools["result"]["tools"].as_array().expect("tools array");
        assert!(arr.len() >= 12);

        let boards = handle_mcp_rpc(
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_boards","arguments":{}}}),
            None,
            None,
        );
        assert_eq!(boards["result"]["isError"], false);
    }
}
