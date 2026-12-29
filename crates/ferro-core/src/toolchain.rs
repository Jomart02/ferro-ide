use serde::{Deserialize, Serialize};
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToolKind {
    Rustc,
    Cargo,
    Rustup,
    ArduinoCli,
    Avrdude,
    ProbeRs,
    Elf2Uf2,
    Picotool,
    Ravedude,
    Espflash,
    Clangd,
    RustAnalyzer,
}

impl ToolKind {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Rustc => "rustc (Компилятор Rust)",
            Self::Cargo => "cargo (Сборка и пакеты Rust)",
            Self::Rustup => "rustup (Таргеты Rust)",
            Self::ArduinoCli => "arduino-cli (Сборка/прошивка/либы C++)",
            Self::Avrdude => "avrdude (Прошивальщик AVR)",
            Self::ProbeRs => "probe-rs (SWD прошивка/отладка ARM & RISC-V)",
            Self::Elf2Uf2 => "elf2uf2-rs (Конвертер UF2 для Pico)",
            Self::Picotool => "picotool (Прошивальщик Raspberry Pi Pico)",
            Self::Ravedude => "ravedude (Запуск Rust на Arduino AVR)",
            Self::Espflash => "espflash (Прошивальщик ESP32/ESP8266)",
            Self::Clangd => "clangd (LSP для C++)",
            Self::RustAnalyzer => "rust-analyzer (LSP для Rust)",
        }
    }

    pub fn executable_name(&self) -> &'static str {
        match self {
            Self::Rustc => "rustc",
            Self::Cargo => "cargo",
            Self::Rustup => "rustup",
            Self::ArduinoCli => "arduino-cli",
            Self::Avrdude => "avrdude",
            Self::ProbeRs => "probe-rs",
            Self::Elf2Uf2 => "elf2uf2-rs",
            Self::Picotool => "picotool",
            Self::Ravedude => "ravedude",
            Self::Espflash => "espflash",
            Self::Clangd => "clangd",
            Self::RustAnalyzer => "rust-analyzer",
        }
    }

    pub fn install_hint(&self) -> &'static str {
        match self {
            Self::Rustc | Self::Cargo | Self::Rustup => "Установите через https://rustup.rs",
            Self::ArduinoCli => "winget install ArduinoSA.CLI или установите Arduino IDE",
            Self::Avrdude => "Устанавливается с ядром arduino:avr (arduino-cli core install arduino:avr)",
            Self::ProbeRs => "cargo install probe-rs-tools",
            Self::Elf2Uf2 => "cargo install elf2uf2-rs",
            Self::Picotool => "Скачайте с github.com/raspberrypi/picotool",
            Self::Ravedude => "cargo install ravedude",
            Self::Espflash => "cargo install espflash",
            Self::Clangd => "Входит в Arduino IDE или LLVM",
            Self::RustAnalyzer => "rustup component add rust-analyzer",
        }
    }

    pub fn all() -> &'static [ToolKind] {
        &[
            Self::Rustc,
            Self::Cargo,
            Self::Rustup,
            Self::ArduinoCli,
            Self::Avrdude,
            Self::ProbeRs,
            Self::Elf2Uf2,
            Self::Picotool,
            Self::Ravedude,
            Self::Espflash,
            Self::Clangd,
            Self::RustAnalyzer,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInfo {
    pub kind: ToolKind,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
}

impl ToolInfo {
    pub fn is_available(&self) -> bool {
        self.path.is_some()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolchainReport {
    pub tools: Vec<ToolInfo>,
    pub rust_targets: Vec<String>,
}

impl ToolchainReport {
    pub fn find(&self, kind: ToolKind) -> Option<&ToolInfo> {
        self.tools.iter().find(|t| t.kind == kind)
    }

    pub fn path_of(&self, kind: ToolKind) -> Option<&Path> {
        self.find(kind).and_then(|t| t.path.as_deref())
    }

    pub fn has_rust_target(&self, target: &str) -> bool {
        self.rust_targets.iter().any(|t| t == target)
    }
}

pub struct ToolchainScanner;

impl ToolchainScanner {
    /// Scan all tools and rustup targets in parallel threads (3-4x faster on Windows).
    pub fn scan() -> ToolchainReport {
        let kinds = ToolKind::all();
        let tools: Vec<ToolInfo> = std::thread::scope(|s| {
            let handles: Vec<_> = kinds
                .iter()
                .map(|&kind| {
                    s.spawn(move || {
                        let mut path = locate_tool(kind);
                        let version = match path.as_deref() {
                            Some(p) => match probe_version(kind, p) {
                                ProbeResult::Version(v) => Some(v),
                                ProbeResult::Unknown => None,
                                ProbeResult::MissingProxy => {
                                    path = None;
                                    None
                                }
                            },
                            None => None,
                        };
                        ToolInfo {
                            kind,
                            path,
                            version,
                        }
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });

        let rust_targets = tools
            .iter()
            .find(|t| t.kind == ToolKind::Rustup)
            .and_then(|t| t.path.as_deref())
            .map(list_rust_targets)
            .unwrap_or_default();

        ToolchainReport {
            tools,
            rust_targets,
        }
    }
}

fn exe_file_name(base: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        format!("{base}.exe")
    }
    #[cfg(not(target_os = "windows"))]
    {
        base.to_string()
    }
}

fn locate_tool(kind: ToolKind) -> Option<PathBuf> {
    let exe = exe_file_name(kind.executable_name());

    // 1. Check PATH
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let candidate = dir.join(&exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // 2. Check ~/.cargo/bin
    if let Some(home) = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME")) {
        let candidate = PathBuf::from(&home).join(".cargo").join("bin").join(&exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // 3. Check well-known Arduino IDE / Arduino15 locations on Windows & Unix
    for candidate in extra_candidates(kind, &exe) {
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

fn extra_candidates(kind: ToolKind, exe: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let home = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let local_app_data = env::var_os("LOCALAPPDATA").map(PathBuf::from);

    // Common Unix user/system bin locations
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(h) = &home {
            out.push(h.join(".local").join("bin").join(exe));
        }
        out.push(PathBuf::from("/usr/local/bin").join(exe));
        out.push(PathBuf::from("/usr/bin").join(exe));
    }

    match kind {
        ToolKind::ArduinoCli | ToolKind::Clangd => {
            let sub = PathBuf::from("resources")
                .join("app")
                .join("lib")
                .join("backend")
                .join("resources")
                .join(exe);

            #[cfg(target_os = "windows")]
            {
                out.push(PathBuf::from(r"C:\Programming\arduino\Arduino IDE").join(&sub));
                out.push(PathBuf::from(r"C:\Program Files\Arduino IDE").join(&sub));
                if let Some(lad) = &local_app_data {
                    out.push(lad.join("Programs").join("Arduino IDE").join(&sub));
                }
            }

            #[cfg(target_os = "linux")]
            {
                out.push(PathBuf::from("/opt/arduino-ide").join(&sub));
                out.push(PathBuf::from("/usr/lib/arduino-ide").join(&sub));
                if let Some(h) = &home {
                    out.push(h.join("arduino-ide").join(&sub));
                    out.push(h.join(".local").join("share").join("arduino-ide").join(&sub));
                }
            }

            #[cfg(target_os = "macos")]
            {
                out.push(
                    PathBuf::from("/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources")
                        .join(exe),
                );
            }
        }
        ToolKind::Avrdude => {
            let mut arduino15_bases = Vec::new();
            if let Some(lad) = &local_app_data {
                arduino15_bases.push(lad.join("Arduino15"));
            }
            if let Some(h) = &home {
                arduino15_bases.push(h.join(".arduino15"));
                arduino15_bases.push(h.join("Library").join("Arduino15"));
            }
            for a15 in arduino15_bases {
                let base = a15
                    .join("packages")
                    .join("arduino")
                    .join("tools")
                    .join("avrdude");
                if let Ok(entries) = std::fs::read_dir(&base) {
                    let mut versions: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
                    versions.sort();
                    versions.reverse();
                    for v in versions {
                        out.push(v.join("bin").join(exe));
                    }
                }
            }
        }
        _ => {}
    }

    out
}

enum ProbeResult {
    Version(String),
    Unknown,
    MissingProxy,
}

fn probe_version(kind: ToolKind, path: &Path) -> ProbeResult {
    let arg = match kind {
        ToolKind::ArduinoCli => "version",
        ToolKind::Avrdude => "-?",
        _ => "--version",
    };

    let mut cmd = Command::new(path);
    cmd.arg(arg);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let Ok(output) = cmd.output() else {
        return ProbeResult::Unknown;
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() && stderr.contains("Unknown binary") {
        return ProbeResult::MissingProxy;
    }

    let combined = format!("{}\n{}", stdout, stderr);
    let picked = combined
        .lines()
        .map(str::trim)
        .find(|line| {
            let l = line.to_ascii_lowercase();
            l.contains("version") || l.contains("версия")
        })
        .or_else(|| combined.lines().map(str::trim).find(|line| !line.is_empty()));

    match picked {
        Some(line) => ProbeResult::Version(line.chars().take(80).collect()),
        None => ProbeResult::Unknown,
    }
}

fn list_rust_targets(rustup: &Path) -> Vec<String> {
    let mut cmd = Command::new(rustup);
    cmd.args(["target", "list", "--installed"]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    match cmd.output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(ToOwned::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}
