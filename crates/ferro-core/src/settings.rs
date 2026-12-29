use crate::i18n::LanguagePreference;
use crate::keybindings::KeybindingsConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SshProfile {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub remote_dir: String,
    pub identity_file: Option<String>,
    pub run_after_upload: bool,
}

impl Default for SshProfile {
    fn default() -> Self {
        Self {
            name: "Raspberry Pi".to_string(),
            host: "raspberrypi.local".to_string(),
            port: 22,
            username: "pi".to_string(),
            remote_dir: "/home/pi/ferro-app".to_string(),
            identity_file: None,
            run_after_upload: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UiPanelsConfig {
    // Left Activity Rail items
    pub rail_devices: bool,
    pub rail_files: bool,
    pub rail_libraries: bool,
    pub rail_toolchains: bool,
    pub rail_extensions: bool,
    pub rail_remote_debug: bool,
    // Bottom Dock tabs
    pub dock_serial: bool,
    pub dock_terminal: bool,
    pub dock_plotter: bool,
    pub dock_problems: bool,
    pub dock_build_log: bool,
    pub dock_pinout: bool,
    pub dock_boards: bool,
}

impl Default for UiPanelsConfig {
    fn default() -> Self {
        Self {
            rail_devices: true,
            rail_files: true,
            rail_libraries: true,
            rail_toolchains: true,
            rail_extensions: true,
            rail_remote_debug: true,
            dock_serial: true,
            dock_terminal: true,
            dock_plotter: true,
            dock_problems: true,
            dock_build_log: true,
            dock_pinout: true,
            dock_boards: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    pub language_pref: LanguagePreference,
    pub active_theme_id: String,
    pub editor_font_size: f32,
    pub default_baud: u32,
    pub auto_reconnect_serial: bool,
    pub lsp_enabled: bool,
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    pub settings_expanded: bool,
    pub panels: UiPanelsConfig,
    pub keybindings: KeybindingsConfig,
    pub last_project_dir: Option<PathBuf>,
    pub disabled_plugins: Vec<String>,
    pub ssh_profiles: Vec<SshProfile>,
    pub active_ssh_profile: usize,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language_pref: LanguagePreference::Auto,
            active_theme_id: "ferro-dark".to_string(),
            editor_font_size: 14.0,
            default_baud: 115200,
            auto_reconnect_serial: true,
            lsp_enabled: true,
            mcp_enabled: true,
            mcp_port: 43117,
            settings_expanded: false,
            panels: UiPanelsConfig::default(),
            keybindings: KeybindingsConfig::default(),
            last_project_dir: None,
            disabled_plugins: Vec::new(),
            ssh_profiles: vec![SshProfile::default()],
            active_ssh_profile: 0,
        }
    }
}

impl AppSettings {
    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("FerroIDE")
    }

    pub fn settings_path() -> PathBuf {
        Self::config_dir().join("settings.json")
    }

    pub fn user_themes_dir() -> PathBuf {
        Self::config_dir().join("themes")
    }

    pub fn user_plugins_dir() -> PathBuf {
        Self::config_dir().join("plugins")
    }

    pub fn ensure_user_dirs() {
        let _ = std::fs::create_dir_all(Self::config_dir());
        let _ = std::fs::create_dir_all(Self::user_themes_dir());
        let _ = std::fs::create_dir_all(Self::user_plugins_dir());
    }

    pub fn load() -> Self {
        Self::ensure_user_dirs();
        let path = Self::settings_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        Self::ensure_user_dirs();
        let path = Self::settings_path();
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, json)
    }

    pub fn is_plugin_enabled(&self, plugin_id: &str) -> bool {
        !self.disabled_plugins.iter().any(|id| id == plugin_id)
    }

    pub fn set_plugin_enabled(&mut self, plugin_id: &str, enabled: bool) {
        self.disabled_plugins.retain(|id| id != plugin_id);
        if !enabled {
            self.disabled_plugins.push(plugin_id.to_string());
        }
    }
}
