use crate::builder::run_command_streaming;
use crate::ffi_bridge::{bridge_cpp_zip_to_rust, extract_zip_archive, sanitize_ident, BridgeReport};
use crate::project::RunnerEvent;
use crate::toolchain::{ToolKind, ToolchainReport};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageSource {
    ArduinoLib,
    ArduinoCore,
    RustCrate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageItem {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub installed: bool,
    pub source: PackageSource,
    #[serde(default)]
    pub install_dir: Option<PathBuf>,
    #[serde(default)]
    pub includes: Vec<String>,
    #[serde(default)]
    pub examples: Vec<PathBuf>,
    #[serde(default)]
    pub rust_equivalent: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ToolchainInstallAction {
    RustTarget(&'static str),
    RustComponent(&'static str),
    CargoCrate(&'static str),
    ArduinoCore {
        core_id: &'static str,
        extra_url: Option<&'static str>,
    },
}

#[derive(Debug, Clone)]
pub enum RustZipImportOutcome {
    NativeRustCrate {
        crate_name: String,
        vendor_path: PathBuf,
    },
    BridgedCppLibrary(BridgeReport),
}

/// Suggest native pure-Rust `embedded-hal` crate alternatives for popular Arduino C++ libraries.
pub fn suggest_rust_equivalent(arduino_lib_name: &str) -> Option<&'static str> {
    let lower = arduino_lib_name.to_ascii_lowercase();
    if lower.contains("mfrc522") || lower.contains("rfid") {
        return Some("mfrc522");
    }
    if lower.contains("liquidcrystal") || lower.contains("hd44780") {
        return Some("hd44780-driver");
    }
    if lower.contains("neopixel") || lower.contains("fastled") || lower.contains("ws2812") {
        return Some("smart-leds");
    }
    if lower.contains("ssd1306") {
        return Some("ssd1306");
    }
    if lower.contains("bme280") || lower.contains("bmp280") {
        return Some("bme280");
    }
    if lower.contains("mpu6050") {
        return Some("mpu6050");
    }
    if lower.contains("dht") {
        return Some("dht-sensor");
    }
    if lower.contains("uln2003") || lower.contains("stepper") {
        return Some("uln2003");
    }
    if lower.contains("onewire") {
        return Some("one-wire-bus");
    }
    if lower.contains("dallas") || lower.contains("ds18b20") {
        return Some("ds18b20");
    }
    if lower.contains("pubsub") || lower.contains("mqtt") {
        return Some("rust-mqtt");
    }
    if lower.contains("ili9341") || lower.contains("st7735") || lower.contains("tft") {
        return Some("mipidsi");
    }
    if lower.contains("ina219") {
        return Some("ina219");
    }
    if lower.contains("ds3231") || lower.contains("rtc") {
        return Some("ds323x");
    }
    None
}

/// Search crates on crates.io via HTTPS JSON API.
pub fn search_rust_crates(query: &str) -> Result<Vec<PackageItem>, String> {
    let encoded: String = query
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '+'
            }
        })
        .collect();
    let url = format!(
        "https://crates.io/api/v1/crates?q={}&per_page=25",
        if encoded.is_empty() {
            "embedded-hal"
        } else {
            &encoded
        }
    );

    let resp = ureq::get(&url)
        .set("User-Agent", "FerroIDE/1.0 (embedded-ide)")
        .call()
        .map_err(|e| format!("crates.io request failed: {}", e))?;

    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Invalid crates.io JSON: {}", e))?;

    let mut items = Vec::new();
    if let Some(arr) = json.get("crates").and_then(|v| v.as_array()) {
        for c in arr {
            let name = c
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let version = c
                .get("max_stable_version")
                .or_else(|| c.get("max_version"))
                .and_then(|v| v.as_str())
                .unwrap_or("0.0.0")
                .to_string();
            let description = c
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if !name.is_empty() {
                let mod_name = name.replace('-', "_");
                items.push(PackageItem {
                    name,
                    version,
                    description,
                    author: "crates.io".to_string(),
                    installed: false,
                    source: PackageSource::RustCrate,
                    install_dir: None,
                    includes: vec![mod_name],
                    examples: Vec::new(),
                    rust_equivalent: None,
                });
            }
        }
    }
    Ok(items)
}

/// Search Arduino C++ libraries using `arduino-cli lib search <q> --format json`.
pub fn search_arduino_libs(arduino_cli: &Path, query: &str) -> Result<Vec<PackageItem>, String> {
    let q = if query.trim().is_empty() {
        "Servo"
    } else {
        query.trim()
    };

    let output = run_hidden_output(arduino_cli, &["lib", "search", q, "--format", "json"])?;
    let json: serde_json::Value = serde_json::from_slice(&output)
        .map_err(|e| format!("Failed to parse arduino-cli JSON: {}", e))?;

    let mut items = Vec::new();
    if let Some(libs) = json.get("libraries").and_then(|v| v.as_array()) {
        for lib in libs.iter().take(40) {
            let name = lib
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let latest = lib.get("latest");
            let version = latest
                .and_then(|l| l.get("version"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let description = latest
                .and_then(|l| l.get("sentence"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let author = latest
                .and_then(|l| l.get("author"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let includes = latest
                .and_then(|l| l.get("provides_includes"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();

            if !name.is_empty() {
                let rust_equivalent = suggest_rust_equivalent(&name).map(ToOwned::to_owned);
                items.push(PackageItem {
                    name,
                    version,
                    description,
                    author,
                    installed: false,
                    source: PackageSource::ArduinoLib,
                    install_dir: None,
                    includes,
                    examples: Vec::new(),
                    rust_equivalent,
                });
            }
        }
    }
    Ok(items)
}

/// List currently installed Arduino C++ libraries (including install_dir, headers, and Rust equivalents).
pub fn list_installed_arduino_libs(arduino_cli: &Path) -> Result<Vec<PackageItem>, String> {
    let output = run_hidden_output(arduino_cli, &["lib", "list", "--format", "json"])?;
    let json: serde_json::Value = serde_json::from_slice(&output)
        .map_err(|e| format!("Failed to parse arduino-cli lib list: {}", e))?;

    let mut items = Vec::new();
    if let Some(libs) = json.get("installed_libraries").and_then(|v| v.as_array()) {
        for entry in libs {
            let lib = entry.get("library").unwrap_or(entry);
            let name = lib
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let version = lib
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let description = lib
                .get("sentence")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let author = lib
                .get("author")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let install_dir = lib
                .get("install_dir")
                .and_then(|v| v.as_str())
                .map(PathBuf::from);
            let includes = lib
                .get("provides_includes")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();

            let examples = lib
                .get("examples")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(PathBuf::from))
                        .collect()
                })
                .unwrap_or_default();

            if !name.is_empty() {
                let rust_equivalent = suggest_rust_equivalent(&name).map(ToOwned::to_owned);
                items.push(PackageItem {
                    name,
                    version,
                    description,
                    author,
                    installed: true,
                    source: PackageSource::ArduinoLib,
                    install_dir,
                    includes,
                    examples,
                    rust_equivalent,
                });
            }
        }
    }
    Ok(items)
}

/// Parse `[dependencies]` names from a project's `Cargo.toml`.
pub fn list_project_rust_deps(project_dir: &Path) -> Vec<PackageItem> {
    let path = project_dir.join("Cargo.toml");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut in_deps = false;
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_deps = t == "[dependencies]";
            if let Some(rest) = t.strip_prefix("[dependencies.") {
                if let Some(name) = rest.strip_suffix(']') {
                    let clean = name.trim().to_string();
                    out.push(PackageItem {
                        includes: vec![clean.replace('-', "_")],
                        name: clean,
                        version: "git/table".to_string(),
                        description: "Cargo.toml dependency".to_string(),
                        author: "local".to_string(),
                        installed: true,
                        source: PackageSource::RustCrate,
                        install_dir: None,
                        examples: Vec::new(),
                        rust_equivalent: None,
                    });
                }
            }
            continue;
        }
        if in_deps && !t.is_empty() && !t.starts_with('#') {
            if let Some((k, v)) = t.split_once('=') {
                let clean = k.trim().to_string();
                out.push(PackageItem {
                    includes: vec![clean.replace('-', "_")],
                    name: clean,
                    version: v.trim().trim_matches('"').to_string(),
                    description: "Cargo.toml dependency".to_string(),
                    author: "local".to_string(),
                    installed: true,
                    source: PackageSource::RustCrate,
                    install_dir: None,
                    examples: Vec::new(),
                    rust_equivalent: None,
                });
            }
        }
    }
    out
}

pub fn spawn_update_arduino_lib_index(arduino_cli: PathBuf) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let ok = run_command_streaming(&arduino_cli, &["lib".into(), "update-index".into()], None, &tx);
        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
}

pub fn spawn_install_arduino_lib(
    arduino_cli: PathBuf,
    lib_name: String,
    uninstall: bool,
) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let action = if uninstall { "uninstall" } else { "install" };
        let ok = run_command_streaming(
            &arduino_cli,
            &["lib".into(), action.into(), lib_name],
            None,
            &tx,
        );
        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
}

/// Install an Arduino C++ library from a `.zip` file (exact same backend as Arduino IDE's "Add .ZIP Library...").
pub fn spawn_install_arduino_zip(
    arduino_cli: PathBuf,
    zip_path: PathBuf,
) -> mpsc::Receiver<RunnerEvent> {
    spawn_arduino_unsafe_install(
        arduino_cli,
        vec![
            "lib".into(),
            "install".into(),
            "--zip-path".into(),
            zip_path.display().to_string(),
        ],
    )
}

/// Install an Arduino C++ library from a Git repository URL (`https://github.com/...`).
pub fn spawn_install_arduino_git(
    arduino_cli: PathBuf,
    git_url: String,
) -> mpsc::Receiver<RunnerEvent> {
    spawn_arduino_unsafe_install(
        arduino_cli,
        vec!["lib".into(), "install".into(), "--git-url".into(), git_url],
    )
}

fn spawn_arduino_unsafe_install(
    arduino_cli: PathBuf,
    args: Vec<String>,
) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(RunnerEvent::Started(format!(
            "ARDUINO_LIBRARY_ENABLE_UNSAFE_INSTALL=true {} {}",
            arduino_cli.display(),
            args.join(" ")
        )));
        let mut cmd = Command::new(&arduino_cli);
        cmd.args(&args)
            .env("ARDUINO_LIBRARY_ENABLE_UNSAFE_INSTALL", "true")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let ok = match cmd.output() {
            Ok(out) => {
                for l in String::from_utf8_lossy(&out.stdout).lines() {
                    let _ = tx.send(RunnerEvent::Stdout(l.to_string()));
                }
                for l in String::from_utf8_lossy(&out.stderr).lines() {
                    let _ = tx.send(RunnerEvent::Stderr(l.to_string()));
                }
                out.status.success()
            }
            Err(e) => {
                let _ = tx.send(RunnerEvent::Error(e.to_string()));
                false
            }
        };

        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
}

/// Import a `.zip` archive into a Rust project:
/// - If the `.zip` contains a `Cargo.toml` -> extracts into `vendor/<crate>` and adds a path dependency!
/// - If the `.zip` contains C/C++ sources (`.c`/`.cpp`/`.h`, e.g. an Arduino library `.zip`) -> automatically bridges it via `cc` + `build.rs` + `src/ffi/`!
pub fn import_zip_into_rust_project(
    zip_path: &Path,
    rust_project_dir: &Path,
) -> Result<RustZipImportOutcome, String> {
    if !rust_project_dir.join("Cargo.toml").is_file() {
        return Err("Open a Rust project folder with Cargo.toml first.".into());
    }
    let stem = zip_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("zip_lib");
    let safe_dir_name = sanitize_ident(stem);
    let vendor_target = rust_project_dir.join("vendor").join(&safe_dir_name);
    let _ = std::fs::remove_dir_all(&vendor_target);

    let extracted_root = extract_zip_archive(zip_path, &vendor_target)?;

    let crate_toml = extracted_root.join("Cargo.toml");
    if crate_toml.is_file() {
        // Native Rust crate from ZIP!
        let toml_text = std::fs::read_to_string(&crate_toml).map_err(|e| e.to_string())?;
        let crate_name = parse_cargo_package_name(&toml_text).unwrap_or_else(|| safe_dir_name.clone());
        let rel = extracted_root
            .strip_prefix(rust_project_dir)
            .unwrap_or(&extracted_root)
            .display()
            .to_string()
            .replace('\\', "/");

        append_cargo_dependency(
            rust_project_dir,
            &crate_name,
            &format!("{{ path = \"{}\" }}", rel),
        )?;

        Ok(RustZipImportOutcome::NativeRustCrate {
            crate_name,
            vendor_path: extracted_root,
        })
    } else {
        // Not a Rust crate — remove vendor folder and run our C/C++ -> Rust FFI bridge!
        let _ = std::fs::remove_dir_all(&vendor_target);
        let report = bridge_cpp_zip_to_rust(zip_path, rust_project_dir)?;
        Ok(RustZipImportOutcome::BridgedCppLibrary(report))
    }
}

pub fn spawn_install_rust_git(
    cargo: PathBuf,
    project_dir: PathBuf,
    git_url: String,
) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let ok = run_command_streaming(
            &cargo,
            &["add".into(), "--git".into(), git_url],
            Some(&project_dir),
            &tx,
        );
        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
}

pub fn spawn_add_or_remove_rust_crate(
    cargo: PathBuf,
    project_dir: PathBuf,
    crate_name: String,
    version: Option<String>,
    remove: bool,
) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut args = vec![if remove {
            "remove".to_string()
        } else {
            "add".to_string()
        }];
        if !remove {
            if let Some(ver) = &version {
                if !ver.is_empty() {
                    args.push(format!("{}@{}", crate_name, ver));
                } else {
                    args.push(crate_name.clone());
                }
            } else {
                args.push(crate_name.clone());
            }
        } else {
            args.push(crate_name.clone());
        }

        let mut ok = run_command_streaming(&cargo, &args, Some(&project_dir), &tx);

        if !ok && !remove {
            let ver_str = version.as_deref().filter(|v| !v.is_empty()).unwrap_or("*");
            if append_cargo_dependency(&project_dir, &crate_name, &format!("\"{}\"", ver_str)).is_ok()
            {
                let _ = tx.send(RunnerEvent::Stdout(format!(
                    "Added {} = \"{}\" directly to Cargo.toml",
                    crate_name, ver_str
                )));
                ok = true;
            }
        }

        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
}

fn parse_cargo_package_name(toml: &str) -> Option<String> {
    let mut in_pkg = false;
    for line in toml.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_pkg = t == "[package]";
            continue;
        }
        if in_pkg {
            if let Some((k, v)) = t.split_once('=') {
                if k.trim() == "name" {
                    return Some(v.trim().trim_matches('"').to_string());
                }
            }
        }
    }
    None
}

fn append_cargo_dependency(project_dir: &Path, name: &str, value_expr: &str) -> Result<(), String> {
    let toml_path = project_dir.join("Cargo.toml");
    let mut content = std::fs::read_to_string(&toml_path).map_err(|e| e.to_string())?;
    let entry = format!("{} = {}\n", name, value_expr);
    if content.contains(&format!("{} =", name)) {
        return Ok(());
    }
    if content.contains("[dependencies]") {
        content = content.replacen("[dependencies]\n", &format!("[dependencies]\n{}", entry), 1);
    } else {
        content.push_str(&format!("\n[dependencies]\n{}", entry));
    }
    std::fs::write(&toml_path, content).map_err(|e| e.to_string())
}

pub fn spawn_toolchain_install(
    toolchains: ToolchainReport,
    action: ToolchainInstallAction,
) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let ok = match action {
            ToolchainInstallAction::RustTarget(target) => {
                if let Some(rustup) = toolchains.path_of(ToolKind::Rustup) {
                    run_command_streaming(
                        rustup,
                        &["target".into(), "add".into(), target.into()],
                        None,
                        &tx,
                    )
                } else {
                    let _ = tx.send(RunnerEvent::Error("rustup not found.".into()));
                    false
                }
            }
            ToolchainInstallAction::RustComponent(comp) => {
                if let Some(rustup) = toolchains.path_of(ToolKind::Rustup) {
                    run_command_streaming(
                        rustup,
                        &["component".into(), "add".into(), comp.into()],
                        None,
                        &tx,
                    )
                } else {
                    let _ = tx.send(RunnerEvent::Error("rustup not found.".into()));
                    false
                }
            }
            ToolchainInstallAction::CargoCrate(pkg) => {
                if let Some(cargo) = toolchains.path_of(ToolKind::Cargo) {
                    run_command_streaming(cargo, &["install".into(), pkg.into()], None, &tx)
                } else {
                    let _ = tx.send(RunnerEvent::Error("cargo not found.".into()));
                    false
                }
            }
            ToolchainInstallAction::ArduinoCore { core_id, extra_url } => {
                if let Some(cli) = toolchains.path_of(ToolKind::ArduinoCli) {
                    let mut args = vec!["core".into(), "install".into(), core_id.into()];
                    if let Some(url) = extra_url {
                        args.push("--additional-urls".into());
                        args.push(url.into());
                    }
                    run_command_streaming(cli, &args, None, &tx)
                } else {
                    let _ = tx.send(RunnerEvent::Error("arduino-cli not found.".into()));
                    false
                }
            }
        };

        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
}

fn run_hidden_output(program: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run {}: {}", program.display(), e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Command failed: {}", err.trim()));
    }
    Ok(out.stdout)
}
