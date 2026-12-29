use crate::board::{Architecture, BoardFamily, FlashMethod};
use crate::project::ProjectLanguage;
use crate::settings::AppSettings;
use crate::theme::{builtin_themes, load_themes_from_dir, ThemeDefinition};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomUsbId {
    pub vid: String,
    pub pid: String,
}

impl CustomUsbId {
    pub fn parse(&self) -> Option<(u16, u16)> {
        let v = u16::from_str_radix(self.vid.trim().trim_start_matches("0x"), 16).ok()?;
        let p = u16::from_str_radix(self.pid.trim().trim_start_matches("0x"), 16).ok()?;
        Some((v, p))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomBoardDef {
    pub id: String,
    pub name: String,
    pub family: BoardFamily,
    pub mcu: String,
    pub arch: Architecture,
    pub arduino_fqbn: Option<String>,
    pub rust_target: Option<String>,
    pub rust_hal: String,
    pub flash_method: FlashMethod,
    pub default_baud: u32,
    #[serde(default)]
    pub usb_ids: Vec<CustomUsbId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomTemplateFile {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomTemplateDef {
    pub id: String,
    pub name: String,
    pub language: ProjectLanguage,
    pub default_board_id: String,
    pub main_file_name: String,
    pub files: Vec<CustomTemplateFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginCommand {
    pub id: String,
    pub title: String,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub description: Option<String>,
}

impl PluginCommand {
    /// Expand VS Code-style placeholders like `${projectDir}`, `${file}`, `${port}`, `${board}`, `${fqbn}`.
    pub fn expand_args(&self, vars: &HashMap<&str, String>) -> Vec<String> {
        self.args
            .iter()
            .map(|arg| {
                let mut out = arg.clone();
                for (k, v) in vars {
                    out = out.replace(&format!("${{{}}}", k), v);
                }
                out
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginSnippet {
    pub id: String,
    pub title: String,
    pub language: ProjectLanguage,
    pub body: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginHooks {
    pub pre_build: Option<String>,
    pub post_build: Option<String>,
    pub pre_flash: Option<String>,
    pub post_flash: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginContributes {
    #[serde(default)]
    pub themes: Vec<ThemeDefinition>,
    #[serde(default)]
    pub boards: Vec<CustomBoardDef>,
    #[serde(default)]
    pub templates: Vec<CustomTemplateDef>,
    #[serde(default)]
    pub commands: Vec<PluginCommand>,
    #[serde(default)]
    pub snippets: Vec<PluginSnippet>,
    #[serde(default)]
    pub hooks: PluginHooks,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    #[serde(default)]
    pub contributes: PluginContributes,
}

#[derive(Debug, Clone)]
pub struct LoadedPlugin {
    pub manifest: PluginManifest,
    pub source_path: Option<PathBuf>,
    pub is_builtin: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ExtensionRegistry {
    pub plugins: Vec<LoadedPlugin>,
    pub themes: Vec<ThemeDefinition>,
}

impl ExtensionRegistry {
    pub fn load(settings: &AppSettings, workspace_root: Option<&Path>) -> Self {
        let mut plugins = builtin_plugins();

        // Load user plugins from %APPDATA%\FerroIDE\plugins\
        load_plugins_from_dir(&AppSettings::user_plugins_dir(), &mut plugins);

        // Load workspace-local plugins from <project>/.ferro/plugins/
        if let Some(root) = workspace_root {
            load_plugins_from_dir(&root.join(".ferro").join("plugins"), &mut plugins);
        }

        for p in &mut plugins {
            p.enabled = settings.is_plugin_enabled(&p.manifest.id);
        }

        let mut themes = builtin_themes();
        themes.extend(load_themes_from_dir(&AppSettings::user_themes_dir()));
        if let Some(root) = workspace_root {
            themes.extend(load_themes_from_dir(&root.join(".ferro").join("themes")));
        }
        for p in plugins.iter().filter(|p| p.enabled) {
            themes.extend(p.manifest.contributes.themes.clone());
        }

        // Deduplicate themes by id (later overrides earlier)
        let mut dedup: Vec<ThemeDefinition> = Vec::new();
        for t in themes {
            if let Some(existing) = dedup.iter_mut().find(|e| e.id == t.id) {
                *existing = t;
            } else {
                dedup.push(t);
            }
        }

        Self {
            plugins,
            themes: dedup,
        }
    }

    pub fn active_theme(&self, id: &str) -> ThemeDefinition {
        self.themes
            .iter()
            .find(|t| t.id == id)
            .cloned()
            .unwrap_or_else(|| builtin_themes().remove(0))
    }

    pub fn enabled_commands(&self) -> Vec<(String, PluginCommand)> {
        let mut out = Vec::new();
        for p in self.plugins.iter().filter(|p| p.enabled) {
            for cmd in &p.manifest.contributes.commands {
                out.push((p.manifest.name.clone(), cmd.clone()));
            }
        }
        out
    }

    pub fn enabled_snippets(&self) -> Vec<(String, PluginSnippet)> {
        let mut out = Vec::new();
        for p in self.plugins.iter().filter(|p| p.enabled) {
            for sn in &p.manifest.contributes.snippets {
                out.push((p.manifest.name.clone(), sn.clone()));
            }
        }
        out
    }

    pub fn enabled_custom_boards(&self) -> Vec<CustomBoardDef> {
        let mut out = Vec::new();
        for p in self.plugins.iter().filter(|p| p.enabled) {
            out.extend(p.manifest.contributes.boards.clone());
        }
        out
    }

    pub fn enabled_custom_templates(&self) -> Vec<CustomTemplateDef> {
        let mut out = Vec::new();
        for p in self.plugins.iter().filter(|p| p.enabled) {
            out.extend(p.manifest.contributes.templates.clone());
        }
        out
    }

    /// Install a plugin from a `ferro-plugin.json` file into the user plugins directory.
    pub fn install_plugin_file(src_manifest: &Path) -> Result<PluginManifest, String> {
        let raw = std::fs::read_to_string(src_manifest)
            .map_err(|e| format!("Failed to read plugin manifest: {}", e))?;
        let manifest: PluginManifest = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid ferro-plugin.json: {}", e))?;

        let dest_dir = AppSettings::user_plugins_dir().join(&manifest.id);
        std::fs::create_dir_all(&dest_dir)
            .map_err(|e| format!("Failed to create plugin folder: {}", e))?;
        std::fs::write(dest_dir.join("ferro-plugin.json"), raw)
            .map_err(|e| format!("Failed to write plugin manifest: {}", e))?;
        Ok(manifest)
    }

    /// Create a ready-to-edit starter plugin in the user plugins directory.
    pub fn scaffold_sample_plugin(plugin_id: &str) -> Result<PathBuf, String> {
        let dir = AppSettings::user_plugins_dir().join(plugin_id);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Cannot create plugin dir: {}", e))?;

        let manifest = PluginManifest {
            id: plugin_id.to_string(),
            name: format!("Custom Plugin ({})", plugin_id),
            version: "0.1.0".to_string(),
            author: "User".to_string(),
            description: "Sample user plugin with custom theme, snippet, and command.".to_string(),
            contributes: PluginContributes {
                themes: vec![],
                boards: vec![],
                templates: vec![],
                commands: vec![PluginCommand {
                    id: format!("{}.hello", plugin_id),
                    title: "Echo Project & Port Info".to_string(),
                    program: if cfg!(target_os = "windows") {
                        "cmd".to_string()
                    } else {
                        "sh".to_string()
                    },
                    args: if cfg!(target_os = "windows") {
                        vec![
                            "/C".into(),
                            "echo Project=${projectDir} Board=${board} Port=${port}".into(),
                        ]
                    } else {
                        vec![
                            "-c".into(),
                            "echo Project=${projectDir} Board=${board} Port=${port}".into(),
                        ]
                    },
                    description: Some("Runs a custom shell command with FerroIDE variables.".into()),
                }],
                snippets: vec![PluginSnippet {
                    id: format!("{}.serial_banner", plugin_id),
                    title: "Serial Banner Snippet".to_string(),
                    language: ProjectLanguage::Cpp,
                    body: "Serial.println(\"=== FerroIDE Custom Plugin Ready ===\");\n".to_string(),
                    description: Some("Prints a custom banner over Serial.".into()),
                }],
                hooks: PluginHooks::default(),
            },
        };

        let manifest_path = dir.join("ferro-plugin.json");
        let json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("Serialization error: {}", e))?;
        std::fs::write(&manifest_path, json)
            .map_err(|e| format!("Failed to write file: {}", e))?;
        Ok(manifest_path)
    }
}

fn load_plugins_from_dir(dir: &Path, out: &mut Vec<LoadedPlugin>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let manifest_path = if p.is_dir() {
            p.join("ferro-plugin.json")
        } else if p.file_name().and_then(|n| n.to_str()) == Some("ferro-plugin.json")
            || p.extension().and_then(|e| e.to_str()) == Some("json")
        {
            p
        } else {
            continue;
        };

        if manifest_path.is_file() {
            if let Ok(raw) = std::fs::read_to_string(&manifest_path) {
                if let Ok(manifest) = serde_json::from_str::<PluginManifest>(&raw) {
                    out.retain(|existing| existing.manifest.id != manifest.id);
                    out.push(LoadedPlugin {
                        manifest,
                        source_path: Some(manifest_path),
                        is_builtin: false,
                        enabled: true,
                    });
                }
            }
        }
    }
}

fn builtin_plugins() -> Vec<LoadedPlugin> {
    vec![
        LoadedPlugin {
            manifest: PluginManifest {
                id: "ferro.embedded-snippets".into(),
                name: "Embedded Snippets Pack".into(),
                version: "1.0.0".into(),
                author: "FerroIDE".into(),
                description: "Useful Rust & Arduino C++ snippets: I2C scanner, PWM, Serial Plotter output, Embassy task."
                    .into(),
                contributes: PluginContributes {
                    snippets: vec![
                        PluginSnippet {
                            id: "i2c-scanner-cpp".into(),
                            title: "Arduino I2C Bus Scanner (C++)".into(),
                            language: ProjectLanguage::Cpp,
                            body: r#"#include <Wire.h>

void scanI2C() {
  Serial.println("Scanning I2C...");
  for (byte addr = 1; addr < 127; addr++) {
    Wire.beginTransmission(addr);
    if (Wire.endTransmission() == 0) {
      Serial.print("Found I2C device at 0x");
      Serial.println(addr, HEX);
    }
  }
}
"#
                            .into(),
                            description: Some("Scans all I2C addresses 0x01..0x7E".into()),
                        },
                        PluginSnippet {
                            id: "plotter-sine-cpp".into(),
                            title: "Serial Plotter Sine Wave Demo (C++)".into(),
                            language: ProjectLanguage::Cpp,
                            body: r#"float t = millis() / 1000.0f;
Serial.print("sin:");
Serial.print(sin(t * 2.0f), 3);
Serial.print(" cos:");
Serial.println(cos(t * 2.0f), 3);
"#
                            .into(),
                            description: Some("Outputs dual channels for Serial Plotter".into()),
                        },
                        PluginSnippet {
                            id: "rust-embassy-task".into(),
                            title: "Embassy Async Blink Task (Rust)".into(),
                            language: ProjectLanguage::Rust,
                            body: r#"#[embassy_executor::task]
async fn blink_task(mut led: Output<'static>) {
    loop {
        led.set_high();
        Timer::after_millis(250).await;
        led.set_low();
        Timer::after_millis(250).await;
    }
}
"#
                            .into(),
                            description: Some("Async LED blink task for embassy-rp / embassy-stm32".into()),
                        },
                    ],
                    ..Default::default()
                },
            },
            source_path: None,
            is_builtin: true,
            enabled: true,
        },
        LoadedPlugin {
            manifest: PluginManifest {
                id: "ferro.rust-tools".into(),
                name: "Rust Formatter & Clippy Tools".into(),
                version: "1.0.0".into(),
                author: "FerroIDE".into(),
                description: "Adds Cargo Format (rustfmt) and Cargo Clippy commands to Command Palette."
                    .into(),
                contributes: PluginContributes {
                    commands: vec![
                        PluginCommand {
                            id: "cargo.fmt".into(),
                            title: "Rust: Format Project (cargo fmt)".into(),
                            program: "cargo".into(),
                            args: vec!["fmt".into()],
                            description: Some("Formats Rust project using rustfmt".into()),
                        },
                        PluginCommand {
                            id: "cargo.clippy".into(),
                            title: "Rust: Run Clippy Linter (cargo clippy)".into(),
                            program: "cargo".into(),
                            args: vec!["clippy".into()],
                            description: Some("Runs Rust Clippy lints".into()),
                        },
                    ],
                    ..Default::default()
                },
            },
            source_path: None,
            is_builtin: true,
            enabled: true,
        },
        LoadedPlugin {
            manifest: PluginManifest {
                id: "ferro.cyberpunk-theme-pack".into(),
                name: "Synthwave / Matrix Theme Pack".into(),
                version: "1.0.0".into(),
                author: "FerroIDE".into(),
                description: "Adds custom high-contrast embedded color themes via contributes.themes."
                    .into(),
                contributes: PluginContributes {
                    themes: vec![ThemeDefinition {
                        id: "matrix-green".into(),
                        name: "Matrix Terminal (Plugin)".into(),
                        author: "FerroIDE Plugin".into(),
                        is_light: false,
                        colors: crate::theme::ThemeColors {
                            bg_panel: "#0B120D".into(),
                            bg_window: "#0F1912".into(),
                            bg_editor: "#080E0A".into(),
                            bg_toolbar: "#0E1711".into(),
                            bg_card: "#132117".into(),
                            border: "#224A2E".into(),
                            accent: "#39FF88".into(),
                            selection: "#1F5132".into(),
                            text_primary: "#C8F5D4".into(),
                            text_muted: "#5A8F6B".into(),
                            syntax_plain: "#C8F5D4".into(),
                            syntax_keyword: "#39FF88".into(),
                            syntax_type: "#5CE1E6".into(),
                            syntax_string: "#B8FF6B".into(),
                            syntax_comment: "#4B7A5A".into(),
                            syntax_number: "#FFE169".into(),
                            syntax_macro: "#FF8A65".into(),
                            syntax_api: "#7CE8FF".into(),
                        },
                    }],
                    ..Default::default()
                },
            },
            source_path: None,
            is_builtin: true,
            enabled: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_command_variables_and_loads_builtins() {
        let cmd = PluginCommand {
            id: "test".into(),
            title: "Test".into(),
            program: "echo".into(),
            args: vec!["--port".into(), "${port}".into(), "${board}".into()],
            description: None,
        };
        let mut vars = HashMap::new();
        vars.insert("port", "COM5".to_string());
        vars.insert("board", "rpi-pico".to_string());
        assert_eq!(cmd.expand_args(&vars), vec!["--port", "COM5", "rpi-pico"]);

        let reg = ExtensionRegistry::load(&AppSettings::default(), None);
        assert!(reg.plugins.len() >= 3);
        assert!(reg.themes.iter().any(|t| t.id == "matrix-green"));
    }
}
