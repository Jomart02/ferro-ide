pub mod board;
pub mod device;
pub mod extensions;
pub mod i18n;
pub mod project;
pub mod serial;
pub mod settings;
pub mod theme;
pub mod toolchain;

pub use board::{Architecture, BoardFamily, BoardSpec, FlashMethod};
pub use device::{DetectedDevice, DeviceConfidence, DeviceConnection, DeviceScanner};
pub use extensions::{
    CustomBoardDef, ExtensionRegistry, LoadedPlugin, PluginCommand, PluginManifest, PluginSnippet,
};
pub use i18n::{detect_system_language, LanguagePreference, UiLanguage};
pub use project::{ProjectLanguage, ProjectTemplate, RunnerEvent, TaskRunner};
pub use serial::{LineEnding, SerialDirection, SerialEntry, SerialMonitor};
pub use settings::{AppSettings, SshProfile};
pub use theme::{parse_hex_rgb, ThemeColors, ThemeDefinition};
pub use toolchain::{ToolInfo, ToolKind, ToolchainReport, ToolchainScanner};
