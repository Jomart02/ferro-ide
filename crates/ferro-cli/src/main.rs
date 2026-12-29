use clap::{Parser, Subcommand};
use ferro_core::{
    board::board_catalog, bridge_cpp_dir_to_rust, bridge_cpp_zip_to_rust, detect_system_language,
    generate_mcp_client_config, run_stdio_mcp_server, uf2, AppSettings, DeviceConfidence,
    DeviceScanner, ExtensionRegistry, LineEnding, SerialMonitor, ToolchainScanner,
    DEFAULT_MCP_PORT,
};
use std::io::{self, BufRead};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "ferro",
    version,
    about = "FerroIDE CLI — Arduino & Raspberry Pi scanner, UF2 flasher, toolchain doctor, plugins & Serial Monitor"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scan connected Arduino / Raspberry Pi devices (COM ports & UF2 drives)
    Scan {
        #[arg(long)]
        json: bool,
    },
    /// List all supported boards (built-in + plugin custom boards)
    Boards,
    /// Check installed toolchains (rustc, cargo, arduino-cli, avrdude, probe-rs, clangd, etc.)
    Doctor,
    /// List loaded plugins and themes
    Plugins,
    /// Convert a 32-bit ELF binary into a Raspberry Pi Pico / Pico 2 UF2 file
    Uf2 {
        /// Path to input .elf file
        elf: PathBuf,
        /// Output .uf2 path (can be directly on RPI-RP2 / RP2350 drive)
        out: PathBuf,
        /// Target board id: rpi-pico (RP2040) or rpi-pico-2 (RP2350)
        #[arg(short, long, default_value = "rpi-pico")]
        board: String,
    },
    /// Open interactive Serial Monitor on a COM port
    Monitor {
        port: String,
        #[arg(short, long, default_value_t = 115200)]
        baud: u32,
    },
    /// Run FerroIDE as an MCP (Model Context Protocol) JSON-RPC stdio server for AI agents
    Mcp {
        /// Port of the live FerroIDE GUI bridge (auto-falls back to headless mode if GUI is closed)
        #[arg(long, default_value_t = DEFAULT_MCP_PORT)]
        bridge_port: u16,
    },
    /// Print ready-to-paste `mcpServers` JSON config for Claude / Cursor / Antigravity / Codex
    McpConfig {
        #[arg(long, default_value_t = DEFAULT_MCP_PORT)]
        bridge_port: u16,
    },
    /// Bridge a C/C++ (or Arduino) library directory or .zip archive into a Rust project via cc + build.rs + FFI
    Bridge {
        /// Path to C/C++ library folder or .zip archive
        source: PathBuf,
        /// Target Rust project directory containing Cargo.toml
        rust_project: PathBuf,
        /// Optional library name override
        #[arg(short, long)]
        name: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Scan { json } => cmd_scan(json),
        Commands::Boards => cmd_boards(),
        Commands::Doctor => cmd_doctor(),
        Commands::Plugins => cmd_plugins(),
        Commands::Uf2 { elf, out, board } => cmd_uf2(&elf, &out, &board),
        Commands::Monitor { port, baud } => cmd_monitor(&port, baud),
        Commands::Mcp { bridge_port } => run_stdio_mcp_server(bridge_port),
        Commands::McpConfig { bridge_port } => {
            let exe = std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "ferro".into());
            println!("{}", generate_mcp_client_config(&exe, bridge_port));
        }
        Commands::Bridge {
            source,
            rust_project,
            name,
        } => {
            let res = if source.extension().and_then(|e| e.to_str()).map(|s| s.eq_ignore_ascii_case("zip")).unwrap_or(false) {
                bridge_cpp_zip_to_rust(&source, &rust_project)
            } else {
                let lib_name = name.unwrap_or_else(|| {
                    source
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "c_lib".into())
                });
                bridge_cpp_dir_to_rust(&source, &lib_name, &rust_project)
            };
            match res {
                Ok(report) => {
                    println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
                }
                Err(e) => {
                    eprintln!("Bridge error: {}", e);
                    std::process::exit(1);
                }
            }
        }
    }
}

fn cmd_scan(as_json: bool) {
    let lang = detect_system_language();
    let devices = DeviceScanner::scan_all();
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&devices).unwrap_or_else(|_| "[]".into())
        );
        return;
    }

    if devices.is_empty() {
        println!(
            "{}",
            lang.tr(
                "Подключённые Arduino / Raspberry Pi устройства не найдены.",
                "No connected Arduino / Raspberry Pi devices found."
            )
        );
        return;
    }

    println!(
        "{}: {}\n",
        lang.tr("Найдено устройств", "Detected devices"),
        devices.len()
    );
    for (idx, dev) in devices.iter().enumerate() {
        let badge = match dev.confidence {
            DeviceConfidence::Exact => "[EXACT]",
            DeviceConfidence::UsbBridgeClone => "[CLONE/BRIDGE]",
            DeviceConfidence::UnknownSerial => "[SERIAL]",
        };
        println!(
            "{}. {} {} — {}",
            idx + 1,
            badge,
            dev.connection.display_label(),
            dev.display_name
        );
        if let Some(vp) = dev.vid_pid_hex() {
            println!("   VID:PID  : {}", vp);
        }
        if let Some(m) = &dev.manufacturer {
            println!("   Vendor   : {}", m);
        }
        if let Some(board_id) = &dev.matched_board_id {
            println!("   Board ID : {}", board_id);
        }
    }
}

fn cmd_boards() {
    let settings = AppSettings::load();
    let ext = ExtensionRegistry::load(&settings, None);
    let boards = board_catalog();
    let custom = ext.enabled_custom_boards();

    println!(
        "FerroIDE Boards (built-in: {}, plugins: {}):\n",
        boards.len(),
        custom.len()
    );
    println!(
        "{:<24} {:<34} {:<20} {:<24}",
        "ID", "Board", "MCU", "Rust target"
    );
    println!("{}", "-".repeat(104));
    for b in boards {
        println!(
            "{:<24} {:<34} {:<20} {:<24}",
            b.id,
            b.name,
            b.mcu,
            b.rust_target.unwrap_or("—")
        );
    }
    for cb in custom {
        println!(
            "{:<24} {:<34} {:<20} {:<24}",
            cb.id,
            cb.name,
            cb.mcu,
            cb.rust_target.as_deref().unwrap_or("—")
        );
    }
}

fn cmd_doctor() {
    let lang = detect_system_language();
    let report = ToolchainScanner::scan();
    println!(
        "FerroIDE Toolchain Doctor (System UI Lang: {}):\n",
        lang.code().to_uppercase()
    );
    for tool in &report.tools {
        let status = if tool.is_available() { "OK  " } else { "MISS" };
        println!("[{}] {}", status, tool.kind.display_name());
        if let Some(path) = &tool.path {
            println!("     Path   : {}", path.display());
        } else {
            println!("     Hint   : {}", tool.kind.install_hint());
        }
        if let Some(ver) = &tool.version {
            println!("     Version: {}", ver);
        }
    }
    println!("\nInstalled Rust targets ({}):", report.rust_targets.len());
    for target in &report.rust_targets {
        println!("  - {}", target);
    }
}

fn cmd_plugins() {
    let settings = AppSettings::load();
    let reg = ExtensionRegistry::load(&settings, None);
    println!("Plugins dir : {}", AppSettings::user_plugins_dir().display());
    println!("Themes dir  : {}\n", AppSettings::user_themes_dir().display());

    println!("Loaded Plugins ({}):", reg.plugins.len());
    for p in &reg.plugins {
        let m = &p.manifest;
        println!(
            "  [{}] {} v{} ({}) — themes:{} boards:{} cmds:{} snippets:{}",
            if p.enabled { "ON " } else { "OFF" },
            m.name,
            m.version,
            m.id,
            m.contributes.themes.len(),
            m.contributes.boards.len(),
            m.contributes.commands.len(),
            m.contributes.snippets.len()
        );
    }

    println!("\nAvailable Themes ({}):", reg.themes.len());
    for t in &reg.themes {
        let active = if t.id == settings.active_theme_id { "*" } else { " " };
        println!("  {} {} ({})", active, t.name, t.id);
    }
}

fn cmd_uf2(elf: &PathBuf, out: &PathBuf, board: &str) {
    let family = uf2::family_id_for_board(board);
    match uf2::convert_elf_file_to_uf2(elf, out, family) {
        Ok(blocks) => {
            println!(
                "Converted {} -> {} ({} blocks, family 0x{:08X})",
                elf.display(),
                out.display(),
                blocks,
                family
            );
        }
        Err(e) => {
            eprintln!("UF2 conversion error: {}", e);
            std::process::exit(1);
        }
    }
}

fn cmd_monitor(port: &str, baud: u32) {
    let mut monitor = SerialMonitor::new();
    if let Err(err) = monitor.connect(port, baud) {
        eprintln!("Error: {}", err);
        std::process::exit(1);
    }

    println!(
        "Serial Monitor connected ({} @ {} baud). Type and press Enter to send (Ctrl+C to exit).",
        port, baud
    );

    let (line_tx, line_rx) = std::sync::mpsc::channel::<String>();
    thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines().map_while(Result::ok) {
            if line_tx.send(line).is_err() {
                break;
            }
        }
    });

    let mut printed = 0usize;
    while monitor.is_connected() {
        let logs = monitor.snapshot_logs();
        while printed < logs.len() {
            let entry = &logs[printed];
            println!("[{}] {}", entry.timestamp, entry.text);
            printed += 1;
        }
        while let Ok(input) = line_rx.try_recv() {
            let _ = monitor.send_text(&input, LineEnding::Lf);
        }
        thread::sleep(Duration::from_millis(25));
    }
}
