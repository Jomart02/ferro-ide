pub mod board;
pub mod builder;
pub mod device;
pub mod diagnostics;
pub mod extensions;
pub mod i18n;
pub mod lsp;
pub mod mcp;
pub mod packages;
pub mod plotter;
pub mod project;
pub mod remote;
pub mod serial;
pub mod settings;
pub mod terminal;
pub mod theme;
pub mod toolchain;
pub mod uf2;

pub use board::{Architecture, BoardFamily, BoardSpec, FlashMethod};
pub use builder::{spawn_build_or_flash, BuildRequest};
pub use device::{DetectedDevice, DeviceConfidence, DeviceConnection, DeviceScanner};
pub use diagnostics::{CompilerDiagnostic, DiagnosticParser, DiagnosticSeverity};
pub use extensions::{
    CustomBoardDef, ExtensionRegistry, LoadedPlugin, PluginCommand, PluginManifest, PluginSnippet,
};
pub use i18n::{detect_system_language, LanguagePreference, UiLanguage};
pub use lsp::{LspClient, LspCompletionItem, LspEvent};
pub use mcp::{
    generate_mcp_client_config, handle_mcp_rpc, run_stdio_mcp_server, IdeCommand, IdeLiveState,
    McpBridgeServer, OpenTabSummary, SerialSnapshotLine, DEFAULT_MCP_PORT,
};
pub use packages::{
    list_installed_arduino_libs, list_project_rust_deps, search_arduino_libs, search_rust_crates,
    spawn_add_or_remove_rust_crate, spawn_install_arduino_lib, spawn_toolchain_install,
    PackageItem, PackageSource, ToolchainInstallAction,
};
pub use plotter::{parse_plotter_line, PlotterBuffer};
pub use project::{ProjectLanguage, ProjectTemplate, RunnerEvent, TaskRunner};
pub use remote::{spawn_probe_rs_rtt, spawn_rpi_ssh_deploy};
pub use serial::{LineEnding, SerialDirection, SerialEntry, SerialMonitor};
pub use settings::{AppSettings, SshProfile, UiPanelsConfig};
pub use terminal::EmbeddedTerminal;
pub use theme::{parse_hex_rgb, ThemeColors, ThemeDefinition};
pub use toolchain::{ToolInfo, ToolKind, ToolchainReport, ToolchainScanner};
