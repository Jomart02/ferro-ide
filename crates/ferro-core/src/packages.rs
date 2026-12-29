use crate::builder::run_command_streaming;
use crate::project::RunnerEvent;
use crate::toolchain::{ToolKind, ToolchainReport};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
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

/// Search crates on crates.io via HTTPS JSON API.
pub fn search_rust_crates(query: &str) -> Result<Vec<PackageItem>, String> {
    let encoded: String = query
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '+' })
        .collect();
    let url = format!(
        "https://crates.io/api/v1/crates?q={}&per_page=25",
        if encoded.is_empty() { "embedded-hal" } else { &encoded }
    );

    let resp = ureq::get(&url)
        .set("User-Agent", "FerroIDE/0.3 (embedded-ide)")
        .call()
        .map_err(|e| format!("crates.io request failed: {}", e))?;

    let json: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Invalid crates.io JSON: {}", e))?;

    let mut items = Vec::new();
    if let Some(arr) = json.get("crates").and_then(|v| v.as_array()) {
        for c in arr {
            let name = c.get("name").and_then(|v| v.as_str()).unwrap_or_default().to_string();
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
                items.push(PackageItem {
                    name,
                    version,
                    description,
                    author: "crates.io".to_string(),
                    installed: false,
                    source: PackageSource::RustCrate,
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
            if !name.is_empty() {
                items.push(PackageItem {
                    name,
                    version,
                    description,
                    author,
                    installed: false,
                    source: PackageSource::ArduinoLib,
                });
            }
        }
    }
    Ok(items)
}

/// List currently installed Arduino C++ libraries.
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
            if !name.is_empty() {
                items.push(PackageItem {
                    name,
                    version,
                    description,
                    author,
                    installed: true,
                    source: PackageSource::ArduinoLib,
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
                    out.push(PackageItem {
                        name: name.trim().to_string(),
                        version: "git/table".to_string(),
                        description: "Cargo.toml dependency".to_string(),
                        author: "local".to_string(),
                        installed: true,
                        source: PackageSource::RustCrate,
                    });
                }
            }
            continue;
        }
        if in_deps && !t.is_empty() && !t.starts_with('#') {
            if let Some((k, v)) = t.split_once('=') {
                out.push(PackageItem {
                    name: k.trim().to_string(),
                    version: v.trim().trim_matches('"').to_string(),
                    description: "Cargo.toml dependency".to_string(),
                    author: "local".to_string(),
                    installed: true,
                    source: PackageSource::RustCrate,
                });
            }
        }
    }
    out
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

        // Fallback: edit Cargo.toml directly if `cargo add` fails offline or isn't available
        if !ok && !remove {
            let toml_path = project_dir.join("Cargo.toml");
            if let Ok(mut content) = std::fs::read_to_string(&toml_path) {
                let ver_str = version.as_deref().filter(|v| !v.is_empty()).unwrap_or("*");
                let entry = format!("{} = \"{}\"\n", crate_name, ver_str);
                if content.contains("[dependencies]") {
                    content = content.replacen(
                        "[dependencies]\n",
                        &format!("[dependencies]\n{}", entry),
                        1,
                    );
                } else {
                    content.push_str(&format!("\n[dependencies]\n{}", entry));
                }
                if std::fs::write(&toml_path, content).is_ok() {
                    let _ = tx.send(RunnerEvent::Stdout(format!(
                        "Added {} = \"{}\" directly to Cargo.toml",
                        crate_name, ver_str
                    )));
                    ok = true;
                }
            }
        }

        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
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
