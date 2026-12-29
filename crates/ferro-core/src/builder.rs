use crate::board::{find_board_by_id, FlashMethod};
use crate::project::{ProjectLanguage, RunnerEvent};
use crate::toolchain::{ToolKind, ToolchainReport};
use crate::uf2::{convert_elf_file_to_uf2, family_id_for_board};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

#[derive(Debug, Clone)]
pub struct BuildRequest {
    pub language: ProjectLanguage,
    pub board_id: String,
    pub custom_fqbn: Option<String>,
    pub custom_rust_target: Option<String>,
    pub project_dir: PathBuf,
    pub port: Option<String>,
    pub uf2_drive: Option<PathBuf>,
    pub upload: bool,
    pub pre_hook: Option<String>,
    pub post_hook: Option<String>,
}

/// Spawn a full Stage-3 compilation & flashing pipeline (C++ via arduino-cli; Rust via cargo + avrdude / UF2 / probe-rs / espflash).
pub fn spawn_build_or_flash(
    req: BuildRequest,
    toolchains: ToolchainReport,
) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        // Optional pre-hook from plugin
        if let Some(hook) = &req.pre_hook {
            let _ = tx.send(RunnerEvent::Started(format!("Hook (pre): {}", hook)));
            if !run_shell_line(hook, &req.project_dir, &tx) {
                let _ = tx.send(RunnerEvent::Finished {
                    success: false,
                    exit_code: Some(1),
                });
                return;
            }
        }

        let ok = match req.language {
            ProjectLanguage::Cpp => run_cpp_pipeline(&req, &toolchains, &tx),
            ProjectLanguage::Rust => run_rust_pipeline(&req, &toolchains, &tx),
        };

        if ok {
            if let Some(hook) = &req.post_hook {
                let _ = tx.send(RunnerEvent::Started(format!("Hook (post): {}", hook)));
                let _ = run_shell_line(hook, &req.project_dir, &tx);
            }
        }

        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
}

fn run_cpp_pipeline(
    req: &BuildRequest,
    toolchains: &ToolchainReport,
    tx: &mpsc::Sender<RunnerEvent>,
) -> bool {
    let Some(cli) = toolchains.path_of(ToolKind::ArduinoCli) else {
        let _ = tx.send(RunnerEvent::Error(
            "arduino-cli not found. Check Toolchains panel.".into(),
        ));
        return false;
    };

    let fqbn = req.custom_fqbn.clone().or_else(|| {
        find_board_by_id(&req.board_id)
            .and_then(|b| b.arduino_fqbn)
            .map(ToOwned::to_owned)
    });

    let Some(fqbn) = fqbn else {
        let _ = tx.send(RunnerEvent::Error(format!(
            "Board '{}' does not have an Arduino FQBN. Use SSH deploy for Linux SBC.",
            req.board_id
        )));
        return false;
    };

    let mut args = vec!["compile".to_string(), "--fqbn".to_string(), fqbn];
    if req.upload {
        let Some(port) = req.port.as_deref().filter(|p| !p.trim().is_empty()) else {
            let _ = tx.send(RunnerEvent::Error(
                "No COM port selected for upload.".into(),
            ));
            return false;
        };
        args.push("--upload".to_string());
        args.push("-p".to_string());
        args.push(port.to_string());
    }
    args.push(req.project_dir.display().to_string());

    run_command_streaming(cli, &args, None, tx)
}

fn run_rust_pipeline(
    req: &BuildRequest,
    toolchains: &ToolchainReport,
    tx: &mpsc::Sender<RunnerEvent>,
) -> bool {
    let Some(cargo) = toolchains.path_of(ToolKind::Cargo) else {
        let _ = tx.send(RunnerEvent::Error("cargo not found.".into()));
        return false;
    };

    if !req.project_dir.join("Cargo.toml").is_file() {
        let _ = tx.send(RunnerEvent::Error(format!(
            "Cargo.toml not found in {}",
            req.project_dir.display()
        )));
        return false;
    }

    let board = find_board_by_id(&req.board_id);
    let target = req
        .custom_rust_target
        .clone()
        .or_else(|| board.and_then(|b| b.rust_target).map(ToOwned::to_owned));

    // Step 1: Compile with cargo
    let mut build_args = vec![if req.upload {
        "build".to_string()
    } else {
        "check".to_string()
    }];
    if req.upload {
        build_args.push("--release".to_string());
    }
    if let Some(t) = &target {
        if t != "avr-none" && toolchains.has_rust_target(t) {
            build_args.push("--target".to_string());
            build_args.push(t.clone());
        }
    }

    if !run_command_streaming(cargo, &build_args, Some(&req.project_dir), tx) {
        return false;
    }

    if !req.upload {
        return true;
    }

    // Step 2: Flash according to board FlashMethod
    let flash_method = board
        .map(|b| b.flash_method)
        .unwrap_or(FlashMethod::ProbeRs);

    let elf = find_newest_elf(&req.project_dir, target.as_deref());

    match flash_method {
        FlashMethod::Avrdude => {
            let Some(port) = req.port.as_deref().filter(|p| !p.trim().is_empty()) else {
                let _ = tx.send(RunnerEvent::Error(
                    "Select a COM port to flash AVR board.".into(),
                ));
                return false;
            };
            if let (Some(avrdude), Some(elf_path)) =
                (toolchains.path_of(ToolKind::Avrdude), elf.as_deref())
            {
                let (mcu, prog, baud) = avrdude_params(&req.board_id);
                let conf_path = avrdude
                    .parent()
                    .and_then(|bin| bin.parent())
                    .map(|root| root.join("etc").join("avrdude.conf"))
                    .filter(|p| p.is_file());
                let flash_arg = format!("flash:w:{}:e", elf_path.display());

                let build_avrdude_args = |b: u32| {
                    let mut a = Vec::new();
                    if let Some(c) = &conf_path {
                        a.push(format!("-C{}", c.display()));
                    }
                    a.push("-v".to_string());
                    a.push(format!("-p{}", mcu));
                    a.push(format!("-c{}", prog));
                    a.push(format!("-P{}", port));
                    a.push(format!("-b{}", b));
                    a.push("-D".to_string());
                    a.push("-U".to_string());
                    a.push(flash_arg.clone());
                    a
                };

                if run_command_streaming(avrdude, &build_avrdude_args(baud), Some(&req.project_dir), tx) {
                    return true;
                }
                // Automatic fallback for Arduino Nano Old Bootloader (57600 baud)
                if req.board_id == "arduino-nano" && baud == 115200 {
                    let _ = tx.send(RunnerEvent::Stdout(
                        "115200 baud did not sync — retrying Arduino Nano Old Bootloader (57600 baud)..."
                            .into(),
                    ));
                    return run_command_streaming(
                        avrdude,
                        &build_avrdude_args(57600),
                        Some(&req.project_dir),
                        tx,
                    );
                }
                return false;
            }
            if toolchains.path_of(ToolKind::Ravedude).is_some() {
                return run_command_streaming(
                    cargo,
                    &["run".into(), "--release".into()],
                    Some(&req.project_dir),
                    tx,
                );
            }
            let _ = tx.send(RunnerEvent::Error(
                "Could not locate compiled .elf or avrdude/ravedude.".into(),
            ));
            false
        }
        FlashMethod::Uf2OrProbeRs => {
            // Priority 1: Direct built-in pure-Rust ELF -> UF2 conversion + auto-copy to BOOTSEL drive!
            if let (Some(drive), Some(elf_path)) = (req.uf2_drive.as_deref(), elf.as_deref()) {
                let family = family_id_for_board(&req.board_id);
                let out_uf2 = drive.join("ferro_firmware.uf2");
                let _ = tx.send(RunnerEvent::Stdout(format!(
                    "Converting ELF -> UF2 (family 0x{:08X}) and flashing to {}...",
                    family,
                    out_uf2.display()
                )));
                match convert_elf_file_to_uf2(elf_path, &out_uf2, family) {
                    Ok(blocks) => {
                        let _ = tx.send(RunnerEvent::Stdout(format!(
                            "Flashed {} UF2 blocks ({} KB) directly to {}!",
                            blocks,
                            (blocks * 256) / 1024,
                            drive.display()
                        )));
                        return true;
                    }
                    Err(e) => {
                        let _ = tx.send(RunnerEvent::Error(format!("UF2 conversion failed: {}", e)));
                        return false;
                    }
                }
            }

            // Priority 2: probe-rs (SWD Debug Probe)
            if let (Some(probe_rs), Some(elf_path)) =
                (toolchains.path_of(ToolKind::ProbeRs), elf.as_deref())
            {
                let chip = if req.board_id == "rpi-pico-2" {
                    "RP235x"
                } else {
                    "RP2040"
                };
                return run_command_streaming(
                    probe_rs,
                    &[
                        "download".into(),
                        "--chip".into(),
                        chip.into(),
                        elf_path.display().to_string(),
                    ],
                    Some(&req.project_dir),
                    tx,
                );
            }

            // Priority 3: picotool or elf2uf2-rs
            if let (Some(picotool), Some(elf_path)) =
                (toolchains.path_of(ToolKind::Picotool), elf.as_deref())
            {
                return run_command_streaming(
                    picotool,
                    &[
                        "load".into(),
                        "-u".into(),
                        "-v".into(),
                        "-x".into(),
                        elf_path.display().to_string(),
                    ],
                    Some(&req.project_dir),
                    tx,
                );
            }
            if let (Some(elf2uf2), Some(elf_path)) =
                (toolchains.path_of(ToolKind::Elf2Uf2), elf.as_deref())
            {
                return run_command_streaming(
                    elf2uf2,
                    &["-d".into(), elf_path.display().to_string()],
                    Some(&req.project_dir),
                    tx,
                );
            }

            let _ = tx.send(RunnerEvent::Error(
                "No BOOTSEL UF2 drive (RPI-RP2 / RP2350) or probe-rs/picotool found. Hold BOOTSEL while plugging Pico into USB!"
                    .into(),
            ));
            false
        }
        FlashMethod::Espflash => {
            if let (Some(espflash), Some(elf_path)) =
                (toolchains.path_of(ToolKind::Espflash), elf.as_deref())
            {
                let mut args = vec!["flash".to_string()];
                if let Some(p) = req.port.as_deref().filter(|s| !s.is_empty()) {
                    args.push("--port".into());
                    args.push(p.into());
                }
                args.push(elf_path.display().to_string());
                return run_command_streaming(espflash, &args, Some(&req.project_dir), tx);
            }
            let _ = tx.send(RunnerEvent::Error(
                "espflash not installed. Install it via Toolchains panel (cargo install espflash)."
                    .into(),
            ));
            false
        }
        FlashMethod::ProbeRs => {
            if let (Some(probe_rs), Some(elf_path)) =
                (toolchains.path_of(ToolKind::ProbeRs), elf.as_deref())
            {
                return run_command_streaming(
                    probe_rs,
                    &["download".into(), elf_path.display().to_string()],
                    Some(&req.project_dir),
                    tx,
                );
            }
            let _ = tx.send(RunnerEvent::Error(
                "probe-rs not installed. Install via Toolchains panel (cargo install probe-rs-tools)."
                    .into(),
            ));
            false
        }
        _ => run_command_streaming(
            cargo,
            &["run".into(), "--release".into()],
            Some(&req.project_dir),
            tx,
        ),
    }
}

fn avrdude_params(board_id: &str) -> (&'static str, &'static str, u32) {
    match board_id {
        "arduino-mega-2560" => ("atmega2560", "wiring", 115200),
        "arduino-leonardo" | "arduino-micro" => ("atmega32u4", "avr109", 57600),
        _ => ("atmega328p", "arduino", 115200),
    }
}

/// Locate the most recently modified compiled ELF artifact under `target/`.
pub fn find_newest_elf(project_dir: &Path, target: Option<&str>) -> Option<PathBuf> {
    let mut search_dirs = Vec::new();
    let target_root = project_dir.join("target");
    if let Some(t) = target {
        search_dirs.push(target_root.join(t).join("release"));
        search_dirs.push(target_root.join(t).join("debug"));
    }
    search_dirs.push(target_root.join("release"));

    // Also scan any nested `<target>/release` folders (e.g. custom AVR specs like `avr-atmega328p`)
    if let Ok(entries) = std::fs::read_dir(&target_root) {
        for e in entries.flatten() {
            let p = e.path().join("release");
            if p.is_dir() && !search_dirs.contains(&p) {
                search_dirs.push(p);
            }
        }
    }

    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for dir in search_dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str());
            let is_candidate = ext == Some("elf") || ext.is_none();
            if !is_candidate {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if let Ok(bytes) = std::fs::read(&path) {
                    if bytes.len() >= 4 && &bytes[0..4] == b"\x7fELF" {
                        let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                        if best.as_ref().map(|(t, _)| mtime > *t).unwrap_or(true) {
                            best = Some((mtime, path));
                        }
                    }
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn run_shell_line(line: &str, cwd: &Path, tx: &mpsc::Sender<RunnerEvent>) -> bool {
    #[cfg(target_os = "windows")]
    {
        run_command_streaming(
            Path::new("cmd"),
            &["/C".into(), line.to_string()],
            Some(cwd),
            tx,
        )
    }
    #[cfg(not(target_os = "windows"))]
    {
        run_command_streaming(
            Path::new("sh"),
            &["-c".into(), line.to_string()],
            Some(cwd),
            tx,
        )
    }
}

pub fn run_command_streaming(
    program: &Path,
    args: &[String],
    cwd: Option<&Path>,
    tx: &mpsc::Sender<RunnerEvent>,
) -> bool {
    let _ = tx.send(RunnerEvent::Started(format!(
        "{} {}",
        program.display(),
        args.join(" ")
    )));

    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    // Automatically add bundled Arduino avr-gcc to PATH so Rust avr-hal projects link cleanly
    if let Some(avr_bin) = discover_avr_gcc_bin() {
        let cur_path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths: Vec<PathBuf> = std::env::split_paths(&cur_path).collect();
        if !paths.iter().any(|p| p == &avr_bin) {
            paths.insert(0, avr_bin);
            if let Ok(joined) = std::env::join_paths(paths) {
                cmd.env("PATH", joined);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(RunnerEvent::Error(format!(
                "Failed to spawn {}: {}",
                program.display(),
                e
            )));
            return false;
        }
    };

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let tx_out = tx.clone();
    let h_out = thread::spawn(move || {
        if let Some(out) = stdout {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = tx_out.send(RunnerEvent::Stdout(line));
            }
        }
    });

    let tx_err = tx.clone();
    let h_err = thread::spawn(move || {
        if let Some(err) = stderr {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                let _ = tx_err.send(RunnerEvent::Stderr(line));
            }
        }
    });

    let status = child.wait();
    let _ = h_out.join();
    let _ = h_err.join();

    matches!(status, Ok(st) if st.success())
}

fn discover_avr_gcc_bin() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Arduino15"));
    }
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".arduino15"));
    }
    for root in roots {
        let tools = root
            .join("packages")
            .join("arduino")
            .join("tools")
            .join("avr-gcc");
        if let Ok(entries) = std::fs::read_dir(&tools) {
            for e in entries.flatten() {
                let bin = e.path().join("bin");
                if bin.is_dir() {
                    return Some(bin);
                }
            }
        }
    }
    None
}
