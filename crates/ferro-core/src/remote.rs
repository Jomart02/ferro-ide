use crate::builder::run_command_streaming;
use crate::project::{ProjectLanguage, RunnerEvent};
use crate::settings::SshProfile;
use crate::toolchain::{ToolKind, ToolchainReport};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;

/// Deploy & run a Rust or C++ project on a Raspberry Pi Linux SBC (Zero / 3 / 4 / 5) over native SSH/SCP.
pub fn spawn_rpi_ssh_deploy(
    profile: SshProfile,
    project_dir: PathBuf,
    language: ProjectLanguage,
) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let target = format!("{}@{}", profile.username, profile.host);
        let mut ssh_base = vec!["-p".to_string(), profile.port.to_string()];
        let mut scp_base = vec!["-P".to_string(), profile.port.to_string(), "-r".to_string()];

        if let Some(key) = profile.identity_file.as_deref().filter(|s| !s.trim().is_empty()) {
            ssh_base.push("-i".into());
            ssh_base.push(key.into());
            scp_base.push("-i".into());
            scp_base.push(key.into());
        }

        // 1. Ensure remote directory exists
        let mut mkdir_args = ssh_base.clone();
        mkdir_args.push(target.clone());
        mkdir_args.push(format!("mkdir -p '{}'", profile.remote_dir));
        if !run_command_streaming(Path::new("ssh"), &mkdir_args, None, &tx) {
            let _ = tx.send(RunnerEvent::Finished {
                success: false,
                exit_code: Some(1),
            });
            return;
        }

        // 2. Upload project directory via SCP
        let mut upload_args = scp_base;
        upload_args.push(project_dir.display().to_string());
        upload_args.push(format!("{}:{}", target, profile.remote_dir));
        if !run_command_streaming(Path::new("scp"), &upload_args, None, &tx) {
            let _ = tx.send(RunnerEvent::Finished {
                success: false,
                exit_code: Some(1),
            });
            return;
        }

        // 3. Build & optionally run remotely on Raspberry Pi
        let folder_name = project_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let remote_proj = format!("{}/{}", profile.remote_dir.trim_end_matches('/'), folder_name);

        let remote_cmd = match language {
            ProjectLanguage::Rust => {
                if profile.run_after_upload {
                    format!("cd '{}' && cargo run --release", remote_proj)
                } else {
                    format!("cd '{}' && cargo build --release", remote_proj)
                }
            }
            ProjectLanguage::Cpp => {
                if profile.run_after_upload {
                    format!(
                        "cd '{}' && g++ -O2 *.cpp -o ferro_app && ./ferro_app",
                        remote_proj
                    )
                } else {
                    format!("cd '{}' && g++ -O2 *.cpp -o ferro_app", remote_proj)
                }
            }
        };

        let mut run_args = ssh_base;
        run_args.push(target);
        run_args.push(remote_cmd);
        let ok = run_command_streaming(Path::new("ssh"), &run_args, None, &tx);

        let _ = tx.send(RunnerEvent::Finished {
            success: ok,
            exit_code: Some(if ok { 0 } else { 1 }),
        });
    });
    rx
}

/// Attach or run firmware with live RTT logging via `probe-rs` (SWD Debug Probe / ST-Link).
pub fn spawn_probe_rs_rtt(
    toolchains: ToolchainReport,
    project_dir: PathBuf,
    chip: String,
    attach_only: bool,
) -> mpsc::Receiver<RunnerEvent> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let Some(probe_rs) = toolchains.path_of(ToolKind::ProbeRs) else {
            let _ = tx.send(RunnerEvent::Error(
                "probe-rs not found. Install it from Toolchains panel (cargo install probe-rs-tools)."
                    .into(),
            ));
            let _ = tx.send(RunnerEvent::Finished {
                success: false,
                exit_code: Some(1),
            });
            return;
        };

        let ok = if attach_only {
            run_command_streaming(
                probe_rs,
                &["attach".into(), "--chip".into(), chip],
                Some(&project_dir),
                &tx,
            )
        } else {
            if let Some(elf) = crate::builder::find_newest_elf(&project_dir, None) {
                run_command_streaming(
                    probe_rs,
                    &[
                        "run".into(),
                        "--chip".into(),
                        chip,
                        elf.display().to_string(),
                    ],
                    Some(&project_dir),
                    &tx,
                )
            } else {
                let _ = tx.send(RunnerEvent::Error(
                    "No compiled .elf found in target/. Build project first.".into(),
                ));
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
