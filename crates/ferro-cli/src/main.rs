use clap::{Parser, Subcommand};
use ferro_core::{
    board::board_catalog, DeviceConfidence, DeviceScanner, LineEnding, SerialMonitor,
    ToolchainScanner,
};
use std::io::{self, BufRead};
use std::thread;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "ferro",
    version,
    about = "FerroIDE CLI — поиск Arduino / Raspberry Pi, диагностика тулчейнов и Serial Monitor"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Найти подключённые платы Arduino, Raspberry Pi (COM-порты и UF2-диски)
    Scan {
        /// Вывести результат в формате JSON
        #[arg(long)]
        json: bool,
    },
    /// Показать список всех поддерживаемых плат
    Boards,
    /// Проверить установленные инструменты (rustc, cargo, arduino-cli, avrdude, probe-rs и др.)
    Doctor,
    /// Открыть консольный Serial Monitor на указанном COM-порте
    Monitor {
        /// Имя порта, например COM3 или /dev/ttyUSB0
        port: String,
        /// Скорость передачи данных (бод)
        #[arg(short, long, default_value_t = 115200)]
        baud: u32,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Scan { json } => cmd_scan(json),
        Commands::Boards => cmd_boards(),
        Commands::Doctor => cmd_doctor(),
        Commands::Monitor { port, baud } => cmd_monitor(&port, baud),
    }
}

fn cmd_scan(as_json: bool) {
    let devices = DeviceScanner::scan_all();
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&devices).unwrap_or_else(|_| "[]".into())
        );
        return;
    }

    if devices.is_empty() {
        println!("Подключённые Arduino / Raspberry Pi устройства не найдены.");
        println!("Подсказка: подключите плату по USB (для Raspberry Pi Pico в режиме прошивки зажмите кнопку BOOTSEL).");
        return;
    }

    println!("Найдено устройств: {}\n", devices.len());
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
            println!("   VID:PID   : {}", vp);
        }
        if let Some(m) = &dev.manufacturer {
            println!("   Производ. : {}", m);
        }
        if let Some(p) = &dev.product {
            println!("   Продукт   : {}", p);
        }
        if let Some(sn) = &dev.serial_number {
            println!("   Серийный  : {}", sn);
        }
        if let Some(board_id) = &dev.matched_board_id {
            println!("   Board ID  : {}", board_id);
        }
        if let Some(note) = &dev.notes {
            println!("   Инфо      : {}", note);
        }
    }
}

fn cmd_boards() {
    let boards = board_catalog();
    println!("Поддерживаемые платы FerroIDE (всего {}):\n", boards.len());
    println!(
        "{:<24} {:<34} {:<20} {:<24}",
        "ID", "Плата", "Чип", "Rust target"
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
}

fn cmd_doctor() {
    let report = ToolchainScanner::scan();
    println!("FerroIDE Toolchain Doctor:\n");
    for tool in &report.tools {
        let status = if tool.is_available() { "OK  " } else { "MISS" };
        println!("[{}] {}", status, tool.kind.display_name());
        if let Some(path) = &tool.path {
            println!("     Путь  : {}", path.display());
        } else {
            println!("     Совет : {}", tool.kind.install_hint());
        }
        if let Some(ver) = &tool.version {
            println!("     Версия: {}", ver);
        }
    }
    println!("\nУстановленные Rust targets ({}):", report.rust_targets.len());
    for target in &report.rust_targets {
        println!("  - {}", target);
    }
}

fn cmd_monitor(port: &str, baud: u32) {
    let mut monitor = SerialMonitor::new();
    if let Err(err) = monitor.connect(port, baud) {
        eprintln!("Ошибка: {}", err);
        std::process::exit(1);
    }

    println!("Serial Monitor запущен ({} @ {} бод). Введите строку и нажмите Enter для отправки (Ctrl+C для выхода).", port, baud);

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
