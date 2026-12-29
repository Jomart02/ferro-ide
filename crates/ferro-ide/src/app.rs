use crate::editor_ops::{
    char_idx_of_line, chord_pressed, delete_line, duplicate_line, find_all_matches,
    line_col_from_char_idx, move_line_down, move_line_up, replace_char_range,
    search_project_files, toggle_line_comment, ProjectSearchHit,
};
use crate::highlight::highlight_code;
use crate::icons::{brand_logo, icon_button, icon_button_sized, rail_button, Icon};
use crate::intellisense::{
    apply_completion, collect_completions, extract_signature_hint, show_completion_popup,
    IntelliSenseState,
};
use crate::pinout_ui::{show_pinout_viewer, PinoutBoard};
use crate::plotter_ui::show_serial_plotter;
use crate::settings_ui::{show_settings_view, SettingsDialogState, SettingsPage};
use crate::theme_ui::UiPalette;
use chrono::Local;
use egui::{Color32, CornerRadius, FontId, RichText, ScrollArea, Stroke, TextEdit, Ui, Vec2};
use ferro_core::board::{board_catalog, find_board_by_id};
use ferro_core::project::{builtin_templates, create_project_from_template};
use ferro_core::serial::STANDARD_BAUD_RATES;
use ferro_core::{
    bridge_cpp_dir_to_rust, generate_mcp_client_config, import_zip_into_rust_project,
    list_installed_arduino_libs, list_project_rust_deps, search_arduino_libs, search_rust_crates,
    spawn_add_or_remove_rust_crate, spawn_build_or_flash, spawn_install_arduino_git,
    spawn_install_arduino_lib, spawn_install_arduino_zip, spawn_install_rust_git,
    spawn_probe_rs_rtt, spawn_rpi_ssh_deploy, spawn_toolchain_install,
    spawn_update_arduino_lib_index, ActionId, AnsiColor, AppSettings, BoardFamily, BuildRequest,
    CompilerDiagnostic, DetectedDevice, DeviceConfidence, DeviceConnection, DeviceScanner,
    DiagnosticParser, DiagnosticSeverity, EmbeddedTerminal, ExtensionRegistry, IdeCommand,
    IdeLiveState, LanguagePreference, LineEnding, LspClient, LspEvent,
    McpBridgeServer, OpenTabSummary, PackageItem, PlotterBuffer, ProjectLanguage, RunnerEvent,
    RustZipImportOutcome, SerialDirection, SerialMonitor, SerialSnapshotLine, TaskRunner, ToolKind,
    ToolchainInstallAction, ToolchainReport, ToolchainScanner, UiLanguage,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarTab {
    Devices,
    Files,
    Libraries,
    Toolchains,
    Extensions,
    RemoteDebug,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BottomTab {
    SerialMonitor,
    Terminal,
    SerialPlotter,
    Problems,
    BuildLog,
    Pinout,
    BoardsCatalog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LibManagerTab {
    CppArduino,
    RustCrates,
}

#[derive(Debug, Clone)]
struct EditorTab {
    title: String,
    path: Option<PathBuf>,
    content: String,
    language: ProjectLanguage,
    dirty: bool,
    highlighted_line: Option<usize>,
}

#[derive(Debug, Clone)]
struct BuildLogLine {
    timestamp: String,
    is_error: bool,
    is_system: bool,
    text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BuildState {
    Idle,
    Running,
    Succeeded,
    Failed,
}

enum PackageSearchResult {
    Ok(Vec<PackageItem>),
    Err(String),
}

pub struct FerroApp {
    // Settings, i18n, Theme & Extensions
    settings: AppSettings,
    settings_dialog: SettingsDialogState,
    lang: UiLanguage,
    extensions: ExtensionRegistry,
    palette: UiPalette,

    // MCP Live Bridge & Embedded Terminal
    mcp_bridge: Option<McpBridgeServer>,
    last_mcp_sync: Instant,
    terminal: EmbeddedTerminal,
    terminal_input: String,

    // Hardware & Toolchains
    devices: Arc<Mutex<Vec<DetectedDevice>>>,
    selected_device_idx: Option<usize>,
    selected_board_id: String,
    toolchains: ToolchainReport,
    toolchain_scan_rx: Option<mpsc::Receiver<ToolchainReport>>,
    toolchains_loading: bool,

    // Workspace & Editor
    project_root: Option<PathBuf>,
    project_files: Vec<PathBuf>,
    tabs: Vec<EditorTab>,
    active_tab: usize,

    // Serial Monitor & Plotter
    serial: SerialMonitor,
    serial_port_override: String,
    serial_baud: u32,
    serial_input: String,
    serial_ending: LineEnding,
    serial_autoscroll: bool,
    serial_timestamps: bool,
    serial_reconnect_after_flash: Option<(String, u32)>,
    serial_ingested_count: usize,
    plotter: PlotterBuffer,
    plotter_demo_phase: f64,

    // Build / Flash / Diagnostics
    build_logs: Vec<BuildLogLine>,
    build_rx: Option<mpsc::Receiver<RunnerEvent>>,
    build_state: BuildState,
    diag_parser: DiagnosticParser,
    diagnostics: Vec<CompilerDiagnostic>,

    // Library Manager
    lib_tab: LibManagerTab,
    lib_query: String,
    lib_git_url: String,
    lib_show_git: bool,
    lib_results: Vec<PackageItem>,
    lib_search_rx: Option<mpsc::Receiver<PackageSearchResult>>,
    lib_loading: bool,

    // LSP, IntelliSense & Pinout
    lsp_client: Option<LspClient>,
    lsp_status: String,
    intellisense: IntelliSenseState,
    pinout_board: PinoutBoard,

    // Remote / Debug
    probe_chip: String,

    // Command Palette, Find/Replace, Project Search, Examples & UI Layout
    show_command_palette: bool,
    palette_query: String,
    is_fullscreen: bool,
    editor_cursor_char: usize,
    pending_cursor_char: Option<usize>,
    show_find_bar: bool,
    show_replace_row: bool,
    find_query: String,
    replace_query: String,
    find_case_sensitive: bool,
    find_match_idx: usize,
    show_project_search: bool,
    project_search_query: String,
    project_search_hits: Vec<ProjectSearchHit>,
    installed_arduino_libs: Vec<PackageItem>,
    examples_rx: Option<mpsc::Receiver<Vec<PackageItem>>>,
    sidebar_open: bool,
    sidebar_tab: SidebarTab,
    temp_sidebar_tab: Option<SidebarTab>,
    bottom_open: bool,
    bottom_tab: BottomTab,
    temp_bottom_tab: Option<BottomTab>,
    board_filter: String,
    status_message: String,
}

impl FerroApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = AppSettings::load();
        let lang = settings.language_pref.resolve();
        let extensions = ExtensionRegistry::load(&settings, settings.last_project_dir.as_deref());
        let active_theme = extensions.active_theme(&settings.active_theme_id);
        let palette = UiPalette::from_theme(&active_theme);
        palette.apply_to_ctx(&cc.egui_ctx, active_theme.is_light);

        // Non-blocking startup: start hardware & toolchain scans in background threads so window opens instantly (<150ms)!
        let devices = Arc::new(Mutex::new(Vec::<DetectedDevice>::new()));
        let devices_bg = Arc::clone(&devices);
        let ctx_bg = cc.egui_ctx.clone();
        thread::spawn(move || loop {
            let scanned = DeviceScanner::scan_all();
            if let Ok(mut guard) = devices_bg.lock() {
                *guard = scanned;
            }
            ctx_bg.request_repaint();
            thread::sleep(Duration::from_secs(2));
        });

        let (tc_tx, tc_rx) = mpsc::channel();
        let ctx_tc = cc.egui_ctx.clone();
        thread::spawn(move || {
            let report = ToolchainScanner::scan();
            let _ = tc_tx.send(report);
            ctx_tc.request_repaint();
        });

        let default_template = &builtin_templates()[0];
        let initial_tab = EditorTab {
            title: default_template.main_file_name.to_string(),
            path: None,
            content: default_template.files[0].1.to_string(),
            language: default_template.language,
            dirty: false,
            highlighted_line: None,
        };

        let mcp_bridge = if settings.mcp_enabled {
            McpBridgeServer::start(settings.mcp_port).ok()
        } else {
            None
        };

        // Lazy terminal: don't spawn powershell.exe until the user opens the Terminal tab!
        let terminal = EmbeddedTerminal::new();

        let settings_dialog = SettingsDialogState::new(&settings);
        let default_baud = settings.default_baud;

        let status_message = lang
            .tr(
                "FerroIDE готова. Ctrl+Shift+P — палитра команд, Ctrl+, — настройки.",
                "FerroIDE ready. Ctrl+Shift+P for Command Palette, Ctrl+, for Settings.",
            )
            .to_string();

        let mut app = Self {
            settings,
            settings_dialog,
            lang,
            extensions,
            palette,
            mcp_bridge,
            last_mcp_sync: Instant::now(),
            terminal,
            terminal_input: String::new(),
            devices,
            selected_device_idx: None,
            selected_board_id: "arduino-uno-r3".to_string(),
            toolchains: ToolchainReport::default(),
            toolchain_scan_rx: Some(tc_rx),
            toolchains_loading: true,
            project_root: None,
            project_files: Vec::new(),
            tabs: vec![initial_tab],
            active_tab: 0,
            serial: SerialMonitor::new(),
            serial_port_override: String::new(),
            serial_baud: default_baud,
            serial_input: String::new(),
            serial_ending: LineEnding::Lf,
            serial_autoscroll: true,
            serial_timestamps: true,
            serial_reconnect_after_flash: None,
            serial_ingested_count: 0,
            plotter: PlotterBuffer::new(),
            plotter_demo_phase: 0.0,
            build_logs: Vec::new(),
            build_rx: None,
            build_state: BuildState::Idle,
            diag_parser: DiagnosticParser::new(),
            diagnostics: Vec::new(),
            lib_tab: LibManagerTab::CppArduino,
            lib_query: String::new(),
            lib_git_url: String::new(),
            lib_show_git: false,
            lib_results: Vec::new(),
            lib_search_rx: None,
            lib_loading: false,
            lsp_client: None,
            lsp_status: "LSP".to_string(),
            intellisense: IntelliSenseState::default(),
            pinout_board: PinoutBoard::ArduinoUno,
            probe_chip: "RP2040".to_string(),
            show_command_palette: false,
            palette_query: String::new(),
            is_fullscreen: false,
            editor_cursor_char: 0,
            pending_cursor_char: None,
            show_find_bar: false,
            show_replace_row: false,
            find_query: String::new(),
            replace_query: String::new(),
            find_case_sensitive: false,
            find_match_idx: 0,
            show_project_search: false,
            project_search_query: String::new(),
            project_search_hits: Vec::new(),
            installed_arduino_libs: Vec::new(),
            examples_rx: None,
            sidebar_open: true,
            sidebar_tab: SidebarTab::Devices,
            temp_sidebar_tab: None,
            bottom_open: true,
            bottom_tab: BottomTab::SerialMonitor,
            temp_bottom_tab: None,
            board_filter: String::new(),
            status_message,
        };

        app.sync_mcp_live_state();
        app.push_build_log(
            true,
            false,
            format!(
                "FerroIDE v1.0 | Lang: {} | MCP Bridge: {}",
                app.lang.code().to_uppercase(),
                app.mcp_bridge
                    .as_ref()
                    .map(McpBridgeServer::endpoint_url)
                    .unwrap_or_else(|| "off".into())
            ),
        );
        app
    }

    fn restart_mcp_bridge(&mut self) {
        self.mcp_bridge = None;
        if self.settings.mcp_enabled {
            match McpBridgeServer::start(self.settings.mcp_port) {
                Ok(srv) => {
                    let url = srv.endpoint_url();
                    self.mcp_bridge = Some(srv);
                    self.sync_mcp_live_state();
                    self.status_message = format!("MCP Bridge online: {}", url);
                }
                Err(e) => {
                    self.status_message = e;
                }
            }
        } else {
            self.status_message = self
                .lang
                .tr("MCP-мост остановлен", "MCP Bridge stopped")
                .to_string();
        }
    }

    fn sync_mcp_live_state(&mut self) {
        let Some(bridge) = &self.mcp_bridge else {
            return;
        };
        let active_tab = self.tabs.get(self.active_tab);
        let open_tabs: Vec<OpenTabSummary> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| OpenTabSummary {
                title: t.title.clone(),
                path: t.path.as_ref().map(|p| p.display().to_string()),
                language: t.language,
                dirty: t.dirty,
                line_count: t.content.lines().count(),
                is_active: i == self.active_tab,
            })
            .collect();

        let serial_all = self.serial.snapshot_logs();
        let serial_start = serial_all.len().saturating_sub(100);
        let serial_recent_lines: Vec<SerialSnapshotLine> = serial_all[serial_start..]
            .iter()
            .map(SerialSnapshotLine::from)
            .collect();

        let mut plotter_latest = HashMap::new();
        for (name, series) in &self.plotter.channels {
            let tail: Vec<f64> = series.iter().rev().take(20).rev().copied().collect();
            plotter_latest.insert(name.clone(), tail);
        }

        let build_start = self.build_logs.len().saturating_sub(80);
        let build_recent_logs: Vec<String> = self.build_logs[build_start..]
            .iter()
            .map(|l| format!("[{}] {}", l.timestamp, l.text))
            .collect();

        let snapshot = IdeLiveState {
            project_dir: self.project_root.as_ref().map(|p| p.display().to_string()),
            selected_board_id: self.selected_board_id.clone(),
            selected_port: self.serial_port_override.clone(),
            active_language: self.active_language().label().to_string(),
            ui_language: self.lang.code().to_string(),
            active_theme: self.settings.active_theme_id.clone(),
            open_tabs,
            active_file_title: active_tab.map(|t| t.title.clone()).unwrap_or_default(),
            active_file_path: active_tab
                .and_then(|t| t.path.as_ref())
                .map(|p| p.display().to_string()),
            active_code: active_tab.map(|t| t.content.clone()).unwrap_or_default(),
            detected_devices: self.current_devices(),
            serial_connected: self.serial.is_connected(),
            serial_port: self.serial.active_connection().map(|(p, _)| p),
            serial_baud: self.serial_baud,
            serial_recent_lines,
            plotter_latest,
            diagnostics: self.diagnostics.clone(),
            build_state: format!("{:?}", self.build_state),
            build_recent_logs,
        };
        bridge.update_state(snapshot);
    }

    fn handle_mcp_commands(&mut self, ctx: &egui::Context) {
        let cmds = self
            .mcp_bridge
            .as_ref()
            .map(McpBridgeServer::poll_commands)
            .unwrap_or_default();

        for cmd in cmds {
            match cmd {
                IdeCommand::WriteCode { content, save } => {
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        tab.content = content;
                        tab.dirty = true;
                    }
                    if save {
                        if let Some(tab) = self.tabs.get(self.active_tab) {
                            if tab.path.is_some() {
                                self.save_active_tab();
                            }
                        }
                    }
                    self.status_message = self
                        .lang
                        .tr(
                            "AI (MCP) обновил код в редакторе",
                            "AI (MCP) updated active code buffer",
                        )
                        .to_string();
                }
                IdeCommand::OpenFile { path } => {
                    self.open_file_in_tab(Path::new(&path));
                }
                IdeCommand::SelectBoardAndPort { board_id, port } => {
                    if let Some(b) = board_id {
                        self.selected_board_id = b.clone();
                        self.sync_pinout_to_board(&b);
                    }
                    if let Some(p) = port {
                        self.serial_port_override = p;
                    }
                }
                IdeCommand::Verify => self.trigger_verify_or_upload(false),
                IdeCommand::Upload => self.trigger_verify_or_upload(true),
                IdeCommand::SerialConnect { port, baud } => {
                    self.serial_port_override = port.clone();
                    self.serial_baud = baud;
                    let _ = self.serial.connect(&port, baud);
                }
                IdeCommand::SerialDisconnect => self.serial.disconnect(),
                IdeCommand::SerialSend { text, line_ending } => {
                    let le = match line_ending.as_str() {
                        "crlf" => LineEnding::CrLf,
                        "cr" => LineEnding::Cr,
                        "none" => LineEnding::None,
                        _ => LineEnding::Lf,
                    };
                    let _ = self.serial.send_text(&text, le);
                }
                IdeCommand::InstallArduinoLib { name } => {
                    if let Some(cli) = self
                        .toolchains
                        .path_of(ToolKind::ArduinoCli)
                        .map(Path::to_path_buf)
                    {
                        self.bottom_open = true;
                        self.bottom_tab = BottomTab::BuildLog;
                        self.build_rx = Some(spawn_install_arduino_lib(cli, name, false));
                    }
                }
                IdeCommand::AddRustCrate { name, version } => {
                    if let (Some(cargo), Some(root)) = (
                        self.toolchains.path_of(ToolKind::Cargo).map(Path::to_path_buf),
                        self.project_root.clone(),
                    ) {
                        self.bottom_open = true;
                        self.bottom_tab = BottomTab::BuildLog;
                        self.build_rx = Some(spawn_add_or_remove_rust_crate(
                            cargo, root, name, version, false,
                        ));
                    }
                }
                IdeCommand::SwitchTheme { theme_id } => {
                    self.apply_theme(ctx, &theme_id);
                }
            }
        }
    }

    fn copy_mcp_config_to_clipboard(&mut self, ctx: &egui::Context) {
        let cli_bin = if cfg!(target_os = "windows") {
            "ferro.exe"
        } else {
            "ferro"
        };
        let ferro_cli = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(cli_bin)))
            .filter(|p| p.is_file())
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "ferro".to_string());
        let cfg = generate_mcp_client_config(&ferro_cli, self.settings.mcp_port);
        ctx.copy_text(cfg);
        self.status_message = self
            .lang
            .tr(
                "MCP JSON-конфиг скопирован в буфер обмена!",
                "MCP JSON config copied to clipboard!",
            )
            .to_string();
    }

    fn apply_theme(&mut self, ctx: &egui::Context, theme_id: &str) {
        self.settings.active_theme_id = theme_id.to_string();
        let theme = self.extensions.active_theme(theme_id);
        self.palette = UiPalette::from_theme(&theme);
        self.palette.apply_to_ctx(ctx, theme.is_light);
        let _ = self.settings.save();
    }

    fn set_language_pref(&mut self, pref: LanguagePreference) {
        self.settings.language_pref = pref;
        self.lang = pref.resolve();
        let _ = self.settings.save();
    }

    fn reload_extensions(&mut self, ctx: &egui::Context) {
        self.extensions =
            ExtensionRegistry::load(&self.settings, self.project_root.as_deref());
        let tid = self.settings.active_theme_id.clone();
        self.apply_theme(ctx, &tid);
    }

    fn is_sidebar_pinned(&self, tab: SidebarTab) -> bool {
        let p = &self.settings.panels;
        match tab {
            SidebarTab::Devices => p.rail_devices,
            SidebarTab::Files => p.rail_files,
            SidebarTab::Libraries => p.rail_libraries,
            SidebarTab::Toolchains => p.rail_toolchains,
            SidebarTab::Extensions => p.rail_extensions,
            SidebarTab::RemoteDebug => p.rail_remote_debug,
        }
    }

    fn is_bottom_pinned(&self, tab: BottomTab) -> bool {
        let p = &self.settings.panels;
        match tab {
            BottomTab::SerialMonitor => p.dock_serial,
            BottomTab::Terminal => p.dock_terminal,
            BottomTab::SerialPlotter => p.dock_plotter,
            BottomTab::Problems => p.dock_problems,
            BottomTab::BuildLog => p.dock_build_log,
            BottomTab::Pinout => p.dock_pinout,
            BottomTab::BoardsCatalog => p.dock_boards,
        }
    }

    fn activate_sidebar_tab(&mut self, tab: SidebarTab) {
        self.sidebar_tab = tab;
        self.sidebar_open = true;
        if self.is_sidebar_pinned(tab) {
            self.temp_sidebar_tab = None;
        } else {
            self.temp_sidebar_tab = Some(tab);
        }
    }

    fn activate_bottom_tab(&mut self, tab: BottomTab) {
        self.bottom_tab = tab;
        self.bottom_open = true;
        if self.is_bottom_pinned(tab) {
            self.temp_bottom_tab = None;
        } else {
            self.temp_bottom_tab = Some(tab);
        }
    }

    fn commit_settings_draft(&mut self, ctx: &egui::Context, new_settings: AppSettings) {
        let old = self.settings.clone();
        self.settings = new_settings;

        if self.settings.language_pref != old.language_pref {
            self.lang = self.settings.language_pref.resolve();
        }
        if self.settings.disabled_plugins != old.disabled_plugins {
            self.extensions =
                ExtensionRegistry::load(&self.settings, self.project_root.as_deref());
        }
        if self.settings.active_theme_id != old.active_theme_id
            || self.settings.disabled_plugins != old.disabled_plugins
        {
            let tid = self.settings.active_theme_id.clone();
            self.apply_theme(ctx, &tid);
        }
        if self.settings.default_baud != old.default_baud {
            self.serial_baud = self.settings.default_baud;
        }
        if !self.settings.lsp_enabled {
            self.lsp_client = None;
            self.lsp_status = "LSP: off".into();
        }
        if self.settings.mcp_enabled != old.mcp_enabled
            || self.settings.mcp_port != old.mcp_port
        {
            self.restart_mcp_bridge();
        }

        // If the currently visible sidebar/bottom tab was disabled in Settings, switch cleanly
        if !self.is_sidebar_pinned(self.sidebar_tab) && self.temp_sidebar_tab != Some(self.sidebar_tab) {
            let all = [
                SidebarTab::Devices,
                SidebarTab::Files,
                SidebarTab::Libraries,
                SidebarTab::Toolchains,
                SidebarTab::Extensions,
                SidebarTab::RemoteDebug,
            ];
            if let Some(first) = all.into_iter().find(|&t| self.is_sidebar_pinned(t)) {
                self.sidebar_tab = first;
            } else {
                self.sidebar_open = false;
            }
        }
        if !self.is_bottom_pinned(self.bottom_tab) && self.temp_bottom_tab != Some(self.bottom_tab) {
            let all = [
                BottomTab::SerialMonitor,
                BottomTab::Terminal,
                BottomTab::SerialPlotter,
                BottomTab::Problems,
                BottomTab::BuildLog,
                BottomTab::Pinout,
                BottomTab::BoardsCatalog,
            ];
            if let Some(first) = all.into_iter().find(|&t| self.is_bottom_pinned(t)) {
                self.bottom_tab = first;
            } else {
                self.bottom_open = false;
            }
        }

        let _ = self.settings.save();
        self.status_message = self
            .lang
            .tr("Настройки применены и сохранены.", "Settings applied and saved.")
            .to_string();
    }

    fn current_devices(&self) -> Vec<DetectedDevice> {
        self.devices.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn refresh_devices_now(&mut self) {
        let scanned = DeviceScanner::scan_all();
        let count = scanned.len();
        if let Ok(mut g) = self.devices.lock() {
            *g = scanned;
        }
        self.status_message = format!(
            "{}: {}",
            self.lang.tr("Найдено устройств", "Detected devices"),
            count
        );
    }

    fn select_device(&mut self, idx: usize, dev: &DetectedDevice) {
        self.selected_device_idx = Some(idx);
        if let Some(board_id) = &dev.matched_board_id {
            self.selected_board_id = board_id.clone();
            if let Some(spec) = find_board_by_id(board_id) {
                self.serial_baud = spec.default_baud;
            }
            self.sync_pinout_to_board(board_id);
        }
        if let Some(port) = dev.connection.com_port() {
            self.serial_port_override = port.to_string();
        }
    }

    fn sync_pinout_to_board(&mut self, board_id: &str) {
        if board_id.contains("pico") {
            self.pinout_board = PinoutBoard::RaspberryPiPico;
            self.probe_chip = if board_id == "rpi-pico-2" {
                "RP235x".into()
            } else {
                "RP2040".into()
            };
        } else if board_id.contains("rpi-") {
            self.pinout_board = PinoutBoard::RaspberryPiHeader40;
        } else if board_id.contains("nano") {
            self.pinout_board = PinoutBoard::ArduinoNano;
        } else if board_id.contains("uno") {
            self.pinout_board = PinoutBoard::ArduinoUno;
        }
    }

    fn active_language(&self) -> ProjectLanguage {
        self.tabs
            .get(self.active_tab)
            .map(|t| t.language)
            .unwrap_or(ProjectLanguage::Cpp)
    }

    fn push_build_log(&mut self, is_system: bool, is_error: bool, text: String) {
        self.build_logs.push(BuildLogLine {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            is_error,
            is_system,
            text,
        });
        if self.build_logs.len() > 2500 {
            self.build_logs.drain(0..500);
        }
    }

    fn trigger_toolchain_scan(&mut self, ctx: &egui::Context) {
        if self.toolchains_loading {
            return;
        }
        self.toolchains_loading = true;
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.toolchain_scan_rx = Some(rx);
        thread::spawn(move || {
            let report = ToolchainScanner::scan();
            let _ = tx.send(report);
            ctx_clone.request_repaint();
        });
    }

    fn poll_background_tasks(&mut self, ctx: &egui::Context) {
        // 0. Poll async toolchain scanner & auto-select first detected device when background scan completes
        if let Some(rx) = &self.toolchain_scan_rx {
            if let Ok(report) = rx.try_recv() {
                let cli_path = report.path_of(ToolKind::ArduinoCli).map(Path::to_path_buf);
                self.toolchains = report;
                self.toolchain_scan_rx = None;
                self.toolchains_loading = false;
                // Background-load installed Arduino libraries & their Examples (zero startup lag!)
                if let Some(cli) = cli_path {
                    let (etx, erx) = mpsc::channel();
                    self.examples_rx = Some(erx);
                    thread::spawn(move || {
                        if let Ok(libs) = list_installed_arduino_libs(&cli) {
                            let _ = etx.send(libs);
                        }
                    });
                }
            }
        }
        if let Some(rx) = &self.examples_rx {
            if let Ok(libs) = rx.try_recv() {
                self.installed_arduino_libs = libs;
                self.examples_rx = None;
            }
        }
        if self.selected_device_idx.is_none() {
            let devs = self.current_devices();
            if let Some(first) = devs.first() {
                self.select_device(0, first);
            }
        }

        self.handle_mcp_commands(ctx);
        if self.last_mcp_sync.elapsed() >= Duration::from_millis(250) {
            self.sync_mcp_live_state();
            self.last_mcp_sync = Instant::now();
        }

        // Feed incoming Serial lines to Serial Plotter
        let logs = self.serial.snapshot_logs();
        if logs.len() < self.serial_ingested_count {
            self.serial_ingested_count = 0;
        }
        while self.serial_ingested_count < logs.len() {
            let entry = &logs[self.serial_ingested_count];
            if entry.direction == SerialDirection::Rx {
                self.plotter.ingest_line(&entry.text);
            }
            self.serial_ingested_count += 1;
        }

        // Poll build/flash/install runner
        let mut finished = false;
        let mut succeeded = false;
        let mut collected = Vec::new();
        if let Some(rx) = &self.build_rx {
            while let Ok(ev) = rx.try_recv() {
                collected.push(ev);
            }
        }
        for ev in collected {
            match ev {
                RunnerEvent::Started(cmd) => {
                    self.build_state = BuildState::Running;
                    self.push_build_log(true, false, format!("> {}", cmd));
                }
                RunnerEvent::Stdout(line) => {
                    if let Some(diag) = self.diag_parser.feed_line(&line) {
                        self.diagnostics.push(diag);
                    }
                    self.push_build_log(false, false, line);
                }
                RunnerEvent::Stderr(line) => {
                    if let Some(diag) = self.diag_parser.feed_line(&line) {
                        self.diagnostics.push(diag);
                    }
                    self.push_build_log(false, true, line);
                }
                RunnerEvent::Finished { success, exit_code } => {
                    finished = true;
                    succeeded = success;
                    self.build_state = if success {
                        BuildState::Succeeded
                    } else {
                        BuildState::Failed
                    };
                    self.status_message = if success {
                        self.lang.tr("Успешно завершено!", "Completed successfully!").to_string()
                    } else {
                        self.lang.tr("Ошибка сборки / прошивки", "Build / flash failed").to_string()
                    };
                    self.push_build_log(
                        true,
                        !success,
                        format!("Exit code: {:?}", exit_code),
                    );
                }
                RunnerEvent::Error(err) => {
                    finished = true;
                    self.build_state = BuildState::Failed;
                    self.status_message = err.clone();
                    self.push_build_log(true, true, err);
                }
            }
        }
        if finished {
            self.build_rx = None;
            if let Some((port, baud)) = self.serial_reconnect_after_flash.take() {
                if succeeded && self.settings.auto_reconnect_serial {
                    let _ = self.serial.connect(&port, baud);
                }
            }
        }

        // Poll library search
        if let Some(rx) = &self.lib_search_rx {
            if let Ok(res) = rx.try_recv() {
                self.lib_loading = false;
                self.lib_search_rx = None;
                match res {
                    PackageSearchResult::Ok(items) => self.lib_results = items,
                    PackageSearchResult::Err(err) => self.status_message = err,
                }
            }
        }

        // Poll LSP
        let lsp_events = self
            .lsp_client
            .as_ref()
            .map(LspClient::poll_events)
            .unwrap_or_default();
        for ev in lsp_events {
            match ev {
                LspEvent::Ready(name) => self.lsp_status = format!("LSP: {} ✓", name),
                LspEvent::Diagnostics { file, items } => {
                    self.diagnostics.retain(|d| d.file != file);
                    self.diagnostics.extend(items);
                }
                LspEvent::Completions(items) => {
                    self.intellisense.lsp_items = items;
                    if self.intellisense.open || self.intellisense.last_trigger_char.is_some() {
                        self.refresh_intellisense(true, false);
                    }
                }
                LspEvent::Log(msg) => self.push_build_log(true, false, format!("[LSP] {}", msg)),
            }
        }
    }

    fn ensure_lsp_for_active_tab(&mut self) {
        if !self.settings.lsp_enabled {
            return;
        }
        let Some(root) = self.project_root.clone() else {
            return;
        };
        let (wanted, kind) = match self.active_language() {
            ProjectLanguage::Rust => ("rust-analyzer", ToolKind::RustAnalyzer),
            ProjectLanguage::Cpp => ("clangd", ToolKind::Clangd),
        };
        if self.lsp_client.as_ref().is_some_and(|c| c.server_name() == wanted) {
            return;
        }
        let Some(exe) = self.toolchains.path_of(kind).map(Path::to_path_buf) else {
            self.lsp_status = format!("LSP: {} (miss)", wanted);
            return;
        };
        if let Ok(mut client) = LspClient::start(wanted, &exe, &root) {
            if let Some(tab) = self.tabs.get(self.active_tab) {
                if let Some(p) = &tab.path {
                    let lid = match tab.language {
                        ProjectLanguage::Rust => "rust",
                        ProjectLanguage::Cpp => "cpp",
                    };
                    let _ = client.did_open(p, lid, &tab.content);
                }
            }
            self.lsp_status = format!("LSP: {}", wanted);
            self.lsp_client = Some(client);
        }
    }

    fn request_lsp_completions(&mut self) {
        self.ensure_lsp_for_active_tab();
        self.refresh_intellisense(true, true);
    }

    fn collect_project_crate_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        let Some(root) = &self.project_root else {
            return out;
        };
        let Ok(toml_text) = std::fs::read_to_string(root.join("Cargo.toml")) else {
            return out;
        };
        let mut in_deps = false;
        for line in toml_text.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                in_deps = t == "[dependencies]"
                    || t.starts_with("[dependencies.")
                    || t.ends_with(".dependencies]");
                if let Some(sub) = t
                    .strip_prefix("[dependencies.")
                    .and_then(|s| s.strip_suffix(']'))
                {
                    out.push(sub.trim().to_string());
                }
                continue;
            }
            if in_deps && !t.is_empty() && !t.starts_with('#') {
                if let Some((k, _)) = t.split_once('=') {
                    let name = k.trim();
                    if !name.is_empty() && !out.iter().any(|x| x == name) {
                        out.push(name.to_string());
                    }
                }
            }
        }
        out
    }

    fn refresh_intellisense(&mut self, manual: bool, query_lsp: bool) {
        let Some(active) = self.tabs.get(self.active_tab) else {
            self.intellisense.close();
            return;
        };
        let active_text = active.content.clone();
        let lang = active.language;
        let tab_path = active.path.clone();
        let cursor = self.editor_cursor_char.min(active_text.chars().count());

        let other_texts: Vec<String> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.active_tab)
            .map(|(_, t)| t.content.clone())
            .collect();
        let other_refs: Vec<&str> = other_texts.iter().map(String::as_str).collect();

        let headers: Vec<String> = self
            .installed_arduino_libs
            .iter()
            .flat_map(|lib| {
                let mut h = Vec::new();
                if let Some(dir) = &lib.install_dir {
                    for sub in [dir.clone(), dir.join("src")] {
                        if let Ok(entries) = std::fs::read_dir(sub) {
                            for e in entries.flatten() {
                                let p = e.path();
                                if p.extension()
                                    .and_then(|x| x.to_str())
                                    .is_some_and(|x| x.eq_ignore_ascii_case("h") || x.eq_ignore_ascii_case("hpp"))
                                {
                                    if let Some(n) = p.file_name().and_then(|x| x.to_str()) {
                                        h.push(n.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
                h
            })
            .collect();

        let crates = if lang == ProjectLanguage::Rust {
            self.collect_project_crate_names()
        } else {
            Vec::new()
        };

        let (ctx, suggestions) = collect_completions(
            &active_text,
            &other_refs,
            cursor,
            lang,
            &self.intellisense.lsp_items,
            &headers,
            &crates,
            manual,
        );

        self.intellisense.signature_hint = extract_signature_hint(&active_text, cursor, lang);

        let lsp_line = ctx.line;
        let lsp_col = ctx.col_utf16;

        self.intellisense.open = !suggestions.is_empty();
        self.intellisense.suggestions = suggestions;
        if self.intellisense.selected >= self.intellisense.suggestions.len() {
            self.intellisense.selected = 0;
        }
        self.intellisense.context = Some(ctx);
        self.intellisense.last_trigger_char = if self.intellisense.open || manual {
            Some(cursor)
        } else {
            None
        };

        // Also query live clangd / rust-analyzer asynchronously with the EXACT cursor (line, col)!
        if query_lsp && self.settings.lsp_enabled {
            self.ensure_lsp_for_active_tab();
            if let (Some(client), Some(path)) = (&mut self.lsp_client, tab_path) {
                let _ = client.did_change(&path, &active_text);
                let _ = client.request_completion(&path, lsp_line, lsp_col);
            }
        }
    }

    fn accept_intellisense(&mut self, idx: usize) {
        let Some(item) = self.intellisense.suggestions.get(idx).cloned() else {
            self.intellisense.close();
            return;
        };
        let Some(ctx) = self.intellisense.context.clone() else {
            self.intellisense.close();
            return;
        };
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            let (updated, new_cursor) = apply_completion(&tab.content, &ctx, &item);
            tab.content = updated;
            tab.dirty = true;
            self.pending_cursor_char = Some(new_cursor);
            self.editor_cursor_char = new_cursor;
            self.intellisense.lsp_dirty = true;
        }
        self.intellisense.close();
        if let Some(tab) = self.tabs.get(self.active_tab) {
            self.intellisense.signature_hint =
                extract_signature_hint(&tab.content, self.editor_cursor_char, tab.language);
        }
    }

    fn save_active_tab(&mut self) {
        let Some(tab) = self.tabs.get_mut(self.active_tab) else {
            return;
        };
        let target_path = if let Some(p) = &tab.path {
            Some(p.clone())
        } else {
            rfd::FileDialog::new()
                .set_file_name(&tab.title)
                .save_file()
        };
        if let Some(path) = target_path {
            if std::fs::write(&path, &tab.content).is_ok() {
                tab.title = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| tab.title.clone());
                tab.language = ProjectLanguage::from_extension(&path);
                tab.path = Some(path.clone());
                tab.dirty = false;
                let content_copy = tab.content.clone();
                if self.project_root.is_none() {
                    if let Some(parent) = path.parent() {
                        self.set_project_root(parent.to_path_buf());
                    }
                } else {
                    self.reload_project_files();
                }
                if let Some(client) = &mut self.lsp_client {
                    let _ = client.did_change(&path, &content_copy);
                }
            }
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Code", &["rs", "ino", "cpp", "c", "h", "hpp", "toml", "json"])
            .pick_file()
        {
            self.open_file_in_tab(&path);
            if self.project_root.is_none() {
                if let Some(parent) = path.parent() {
                    self.set_project_root(parent.to_path_buf());
                }
            }
        }
    }

    fn open_folder_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            self.set_project_root(dir);
            if let Some(first_code) = self
                .project_files
                .iter()
                .find(|p| {
                    matches!(
                        p.extension().and_then(|e| e.to_str()),
                        Some("rs") | Some("ino") | Some("cpp")
                    )
                })
                .cloned()
            {
                self.open_file_in_tab(&first_code);
            }
        }
    }

    fn set_project_root(&mut self, dir: PathBuf) {
        self.project_root = Some(dir.clone());
        self.settings.last_project_dir = Some(dir.clone());
        let _ = self.settings.save();
        self.reload_project_files();
        self.sidebar_open = true;
        self.sidebar_tab = SidebarTab::Files;
        let _ = self.terminal.start(Some(&dir), self.settings.mcp_port);
        self.ensure_lsp_for_active_tab();
    }

    fn reload_project_files(&mut self) {
        self.project_files.clear();
        if let Some(root) = self.project_root.clone() {
            collect_files(&root, &mut self.project_files, 0);
            self.project_files.sort();
        }
    }

    fn open_file_in_tab(&mut self, path: &Path) {
        if let Some(idx) = self.tabs.iter().position(|t| t.path.as_deref() == Some(path)) {
            self.active_tab = idx;
            return;
        }
        if let Ok(content) = std::fs::read_to_string(path) {
            let title = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "untitled".into());
            let language = ProjectLanguage::from_extension(path);
            let copy = content.clone();
            self.tabs.push(EditorTab {
                title,
                path: Some(path.to_path_buf()),
                content,
                language,
                dirty: false,
                highlighted_line: None,
            });
            self.active_tab = self.tabs.len() - 1;
            self.ensure_lsp_for_active_tab();
            if let Some(client) = &mut self.lsp_client {
                let lid = match language {
                    ProjectLanguage::Rust => "rust",
                    ProjectLanguage::Cpp => "cpp",
                };
                let _ = client.did_open(path, lid, &copy);
            }
        }
    }

    fn jump_to_diagnostic(&mut self, diag: &CompilerDiagnostic) {
        let candidate = PathBuf::from(&diag.file);
        let resolved = if candidate.is_file() {
            Some(candidate)
        } else {
            self.project_root
                .as_ref()
                .map(|r| r.join(&diag.file))
                .filter(|p| p.is_file())
        };
        if let Some(p) = resolved {
            self.open_file_in_tab(&p);
        }
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.highlighted_line = Some(diag.line);
        }
    }

    fn load_template_in_editor(&mut self, template_id: &str, save_to_disk: bool) {
        if let Some(tpl) = builtin_templates().iter().find(|t| t.id == template_id) {
            self.selected_board_id = tpl.default_board_id.to_string();
            self.sync_pinout_to_board(tpl.default_board_id);
            if save_to_disk {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    if let Ok(main_path) = create_project_from_template(tpl, &dir) {
                        self.set_project_root(dir);
                        self.open_file_in_tab(&main_path);
                    }
                }
            } else {
                let main_content = tpl
                    .files
                    .iter()
                    .find(|(n, _)| *n == tpl.main_file_name)
                    .map(|(_, c)| *c)
                    .unwrap_or("");
                self.tabs.push(EditorTab {
                    title: tpl.main_file_name.to_string(),
                    path: None,
                    content: main_content.to_string(),
                    language: tpl.language,
                    dirty: true,
                    highlighted_line: None,
                });
                self.active_tab = self.tabs.len() - 1;
            }
        }
    }

    fn trigger_verify_or_upload(&mut self, upload: bool) {
        if self.build_rx.is_some() {
            return;
        }
        if let Some(tab) = self.tabs.get(self.active_tab) {
            if tab.path.is_some() && tab.dirty {
                self.save_active_tab();
            }
        }
        self.diagnostics.clear();
        self.diag_parser = DiagnosticParser::new();
        self.bottom_open = true;
        self.bottom_tab = BottomTab::BuildLog;
        let lang = self.active_language();

        if upload {
            if let Some((port, baud)) = self.serial.active_connection() {
                self.serial_reconnect_after_flash = Some((port, baud));
                self.serial.disconnect();
            }
        }

        let project_dir = match lang {
            ProjectLanguage::Cpp => {
                if let Some(path) = self.tabs.get(self.active_tab).and_then(|t| t.path.clone()) {
                    path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
                } else {
                    let tmp = std::env::temp_dir().join("ferro_ide_scratch_sketch");
                    let _ = std::fs::create_dir_all(&tmp);
                    if let Some(tab) = self.tabs.get(self.active_tab) {
                        let _ = std::fs::write(tmp.join("ferro_ide_scratch_sketch.ino"), &tab.content);
                    }
                    tmp
                }
            }
            ProjectLanguage::Rust => {
                if let Some(root) = self.project_root.clone() {
                    root
                } else {
                    self.push_build_log(true, true, "Open/create a Rust folder with Cargo.toml first.".into());
                    self.build_state = BuildState::Failed;
                    return;
                }
            }
        };

        let devices = self.current_devices();
        let uf2_drive = devices.iter().find_map(|d| match &d.connection {
            DeviceConnection::Uf2Drive(p) => Some(p.clone()),
            _ => None,
        });
        let custom_board = self
            .extensions
            .enabled_custom_boards()
            .into_iter()
            .find(|b| b.id == self.selected_board_id);

        let req = BuildRequest {
            language: lang,
            board_id: self.selected_board_id.clone(),
            custom_fqbn: custom_board.as_ref().and_then(|b| b.arduino_fqbn.clone()),
            custom_rust_target: custom_board.as_ref().and_then(|b| b.rust_target.clone()),
            project_dir,
            port: Some(self.serial_port_override.trim().to_string()),
            uf2_drive,
            upload,
            pre_hook: None,
            post_hook: None,
        };
        self.build_rx = Some(spawn_build_or_flash(req, self.toolchains.clone()));
    }

    fn run_plugin_command(&mut self, cmd: &ferro_core::PluginCommand) {
        if self.build_rx.is_some() {
            return;
        }
        let mut vars: HashMap<&str, String> = HashMap::new();
        vars.insert(
            "projectDir",
            self.project_root
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| ".".into()),
        );
        vars.insert(
            "file",
            self.tabs
                .get(self.active_tab)
                .and_then(|t| t.path.as_ref())
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        );
        vars.insert("port", self.serial_port_override.clone());
        vars.insert("board", self.selected_board_id.clone());
        vars.insert(
            "fqbn",
            find_board_by_id(&self.selected_board_id)
                .and_then(|b| b.arduino_fqbn)
                .unwrap_or("")
                .to_string(),
        );
        self.bottom_open = true;
        self.bottom_tab = BottomTab::BuildLog;
        self.build_rx = Some(TaskRunner::spawn(
            PathBuf::from(&cmd.program),
            cmd.expand_args(&vars),
            self.project_root.clone(),
        ));
    }

    fn insert_snippet(&mut self, body: &str) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if !tab.content.ends_with('\n') && !tab.content.is_empty() {
                tab.content.push('\n');
            }
            tab.content.push_str(body);
            tab.dirty = true;
        }
    }

    fn start_library_search(&mut self, installed_only: bool) {
        if self.lib_loading {
            return;
        }
        self.lib_loading = true;
        let query = self.lib_query.clone();
        let tab = self.lib_tab;
        let cli = self.toolchains.path_of(ToolKind::ArduinoCli).map(Path::to_path_buf);
        let root = self.project_root.clone();
        let (tx, rx) = mpsc::channel();
        self.lib_search_rx = Some(rx);

        thread::spawn(move || {
            let res = match tab {
                LibManagerTab::CppArduino => match cli {
                    Some(c) => {
                        let out = if installed_only {
                            list_installed_arduino_libs(&c)
                        } else {
                            search_arduino_libs(&c, &query)
                        };
                        match out {
                            Ok(v) => PackageSearchResult::Ok(v),
                            Err(e) => PackageSearchResult::Err(e),
                        }
                    }
                    None => PackageSearchResult::Err("arduino-cli not found".into()),
                },
                LibManagerTab::RustCrates => {
                    if installed_only {
                        match root {
                            Some(r) => PackageSearchResult::Ok(list_project_rust_deps(&r)),
                            None => PackageSearchResult::Err("Open a Rust project folder first".into()),
                        }
                    } else {
                        match search_rust_crates(&query) {
                            Ok(v) => PackageSearchResult::Ok(v),
                            Err(e) => PackageSearchResult::Err(e),
                        }
                    }
                }
            };
            let _ = tx.send(res);
        });
    }

    fn install_or_remove_package(&mut self, item: &PackageItem, remove: bool) {
        self.bottom_open = true;
        self.bottom_tab = BottomTab::BuildLog;
        match self.lib_tab {
            LibManagerTab::CppArduino => {
                if let Some(cli) = self.toolchains.path_of(ToolKind::ArduinoCli).map(Path::to_path_buf) {
                    self.build_rx = Some(spawn_install_arduino_lib(cli, item.name.clone(), remove));
                }
            }
            LibManagerTab::RustCrates => {
                if let (Some(cargo), Some(root)) = (
                    self.toolchains.path_of(ToolKind::Cargo).map(Path::to_path_buf),
                    self.project_root.clone(),
                ) {
                    self.build_rx = Some(spawn_add_or_remove_rust_crate(
                        cargo,
                        root,
                        item.name.clone(),
                        Some(item.version.clone()),
                        remove,
                    ));
                }
            }
        }
    }

    // ==================== MODERN WORKBENCH UI ====================

    /// Sleek modern top command bar — pure icon-only buttons + centered Command Bar + Target Pill.
    fn ui_top_command_bar(&mut self, ctx: &egui::Context) {
        let devices = self.current_devices();
        let lang = self.lang;
        let palette = self.palette;

        egui::TopBottomPanel::top("top_command_bar")
            .exact_height(42.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_toolbar)
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    // Left: Crisp vector FerroIDE Logo + uniform 28x28 Icon-Only Action Buttons
                    brand_logo(ui, &palette);
                    ui.add_space(4.0);

                    let busy = self.build_rx.is_some();
                    if icon_button_sized(
                        ui,
                        Icon::Check,
                        28.0,
                        &palette,
                        false,
                        !busy,
                        Some(Color32::from_rgb(100, 220, 140)),
                        lang.tr("Проверить / Собрать проект (Verify)", "Verify / Build Project"),
                    )
                    .clicked()
                    {
                        self.trigger_verify_or_upload(false);
                    }
                    if icon_button_sized(
                        ui,
                        Icon::Bolt,
                        28.0,
                        &palette,
                        false,
                        !busy,
                        Some(palette.accent),
                        lang.tr("Собрать и прошить устройство (Upload)", "Build & Flash Device"),
                    )
                    .clicked()
                    {
                        self.trigger_verify_or_upload(true);
                    }

                    ui.separator();

                    // Icon-only New Project popup
                    let new_btn = icon_button_sized(
                        ui,
                        Icon::FilePlus,
                        28.0,
                        &palette,
                        false,
                        true,
                        None,
                        lang.tr("Новый проект из шаблона", "New project from template"),
                    );
                    let popup_id = ui.make_persistent_id("new_tpl_popup");
                    if new_btn.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(popup_id));
                    }
                    let installed_examples: Vec<(String, PathBuf)> = self
                        .installed_arduino_libs
                        .iter()
                        .flat_map(|lib| {
                            lib.examples.iter().map(move |ex| {
                                let ex_name = ex
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "Example".into());
                                (format!("{} / {}", lib.name, ex_name), ex.clone())
                            })
                        })
                        .collect();
                    let mut open_example_dir: Option<PathBuf> = None;

                    egui::popup_below_widget(
                        ui,
                        popup_id,
                        &new_btn,
                        egui::PopupCloseBehavior::CloseOnClick,
                        |ui| {
                            ui.set_min_width(270.0);
                            ui.label(RichText::new(lang.tr("Открыть в редакторе:", "Open in tab:")).small().weak());
                            for tpl in builtin_templates() {
                                if ui.button(tpl.name).clicked() {
                                    self.load_template_in_editor(tpl.id, false);
                                }
                            }
                            ui.separator();
                            ui.label(RichText::new(lang.tr("Создать папку на диске:", "Create folder on disk:")).small().weak());
                            for tpl in builtin_templates() {
                                if ui.button(format!("+ {}", tpl.name)).clicked() {
                                    self.load_template_in_editor(tpl.id, true);
                                }
                            }
                            if !installed_examples.is_empty() {
                                ui.separator();
                                ui.label(
                                    RichText::new(lang.tr("Примеры библиотек (Arduino):", "Library Examples:"))
                                        .small()
                                        .color(palette.accent),
                                );
                                ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                                    for (title, dir) in &installed_examples {
                                        if ui.button(title).clicked() {
                                            open_example_dir = Some(dir.clone());
                                        }
                                    }
                                });
                            }
                        },
                    );
                    if let Some(ex_dir) = open_example_dir {
                        self.open_example_sketch(&ex_dir);
                    }

                    if icon_button_sized(
                        ui,
                        Icon::Folder,
                        28.0,
                        &palette,
                        false,
                        true,
                        None,
                        lang.tr("Открыть папку проекта", "Open project folder"),
                    )
                    .clicked()
                    {
                        self.open_folder_dialog();
                    }
                    if icon_button_sized(
                        ui,
                        Icon::File,
                        28.0,
                        &palette,
                        false,
                        true,
                        None,
                        lang.tr("Открыть файл", "Open file"),
                    )
                    .clicked()
                    {
                        self.open_file_dialog();
                    }
                    if icon_button_sized(
                        ui,
                        Icon::Save,
                        28.0,
                        &palette,
                        false,
                        true,
                        None,
                        lang.tr("Сохранить файл (Ctrl+S)", "Save file (Ctrl+S)"),
                    )
                    .clicked()
                    {
                        self.save_active_tab();
                    }

                    ui.separator();

                    // Center Command Palette trigger pill (exact 28px height matching icon buttons)
                    let pill_w = (ui.available_width() - 510.0).clamp(160.0, 320.0);
                    let (pill_rect, pill_resp) =
                        ui.allocate_exact_size(Vec2::new(pill_w, 28.0), egui::Sense::click());
                    ui.painter().rect_filled(
                        pill_rect,
                        CornerRadius::same(7),
                        if pill_resp.hovered() {
                            palette.bg_card
                        } else {
                            palette.bg_editor
                        },
                    );
                    ui.painter().rect_stroke(
                        pill_rect,
                        CornerRadius::same(7),
                        Stroke::new(1.0_f32, palette.border),
                        egui::StrokeKind::Inside,
                    );
                    crate::icons::paint_icon(
                        ui.painter(),
                        egui::Rect::from_min_size(
                            egui::Pos2::new(pill_rect.left() + 8.0, pill_rect.center().y - 6.5),
                            Vec2::splat(13.0),
                        ),
                        Icon::Search,
                        palette.text_muted,
                    );
                    ui.painter().text(
                        egui::Pos2::new(pill_rect.left() + 28.0, pill_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        lang.tr("FerroIDE · Команды (Ctrl+Shift+P)", "FerroIDE · Commands (Ctrl+Shift+P)"),
                        FontId::proportional(12.0),
                        palette.text_muted,
                    );
                    if pill_resp.clicked() {
                        self.show_command_palette = true;
                        self.palette_query.clear();
                    }

                    // Right: Hardware target selectors + Refresh + MCP + Settings icons (uniform 28x28)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if icon_button_sized(
                            ui,
                            Icon::Settings,
                            28.0,
                            &palette,
                            self.settings_dialog.open,
                            true,
                            None,
                            lang.tr("Настройки (Ctrl+,)", "Settings (Ctrl+,)"),
                        )
                        .clicked()
                        {
                            self.settings_dialog.toggle_with(&self.settings);
                        }

                        // Live MCP Bridge icon button
                        let mcp_online = self.mcp_bridge.is_some();
                        if icon_button_sized(
                            ui,
                            Icon::Sparkle,
                            28.0,
                            &palette,
                            self.settings_dialog.open
                                && self.settings_dialog.page == SettingsPage::McpAi,
                            true,
                            Some(if mcp_online {
                                Color32::from_rgb(95, 225, 140)
                            } else {
                                palette.text_muted
                            }),
                            &if mcp_online {
                                format!(
                                    "MCP Live Bridge ON (127.0.0.1:{}) — {}",
                                    self.settings.mcp_port,
                                    lang.tr("нажмите для настройки AI/MCP", "click to configure AI/MCP")
                                )
                            } else {
                                lang.tr("MCP-мост выключен — открыть настройки", "MCP Bridge off — open settings")
                                    .to_string()
                            },
                        )
                        .clicked()
                        {
                            self.settings_dialog
                                .open_with(&self.settings, Some(SettingsPage::McpAi));
                        }

                        if icon_button_sized(
                            ui,
                            Icon::Refresh,
                            28.0,
                            &palette,
                            false,
                            true,
                            None,
                            lang.tr("Сканировать COM-порты и UF2-диски", "Scan COM ports & UF2 drives"),
                        )
                        .clicked()
                        {
                            self.refresh_devices_now();
                        }

                        // Compact Device / COM selector
                        let dev_lbl = self
                            .selected_device_idx
                            .and_then(|i| devices.get(i))
                            .map(|d| d.connection.display_label())
                            .unwrap_or_else(|| {
                                if self.serial_port_override.is_empty() {
                                    "USB —".into()
                                } else {
                                    self.serial_port_override.clone()
                                }
                            });
                        egui::ComboBox::from_id_salt("top_dev_combo")
                            .width(110.0)
                            .selected_text(dev_lbl)
                            .show_ui(ui, |ui| {
                                if devices.is_empty() {
                                    ui.label(lang.tr("Платы не найдены", "No devices"));
                                } else {
                                    for (idx, dev) in devices.iter().enumerate() {
                                        if ui
                                            .selectable_label(
                                                self.selected_device_idx == Some(idx),
                                                dev.short_label(),
                                            )
                                            .clicked()
                                        {
                                            self.select_device(idx, dev);
                                        }
                                    }
                                }
                            });

                        // Compact Board selector
                        let board_lbl = find_board_by_id(&self.selected_board_id)
                            .map(|b| b.name.to_string())
                            .unwrap_or_else(|| self.selected_board_id.clone());
                        egui::ComboBox::from_id_salt("top_board_combo")
                            .width(175.0)
                            .selected_text(board_lbl)
                            .show_ui(ui, |ui| {
                                for fam in [
                                    BoardFamily::ArduinoAvr,
                                    BoardFamily::ArduinoArm,
                                    BoardFamily::RaspberryPiMcu,
                                    BoardFamily::RaspberryPiSbc,
                                    BoardFamily::Espressif,
                                    BoardFamily::Stm32,
                                ] {
                                    ui.label(RichText::new(fam.to_string()).small().weak());
                                    for b in board_catalog().iter().filter(|b| b.family == fam) {
                                        if ui
                                            .selectable_value(
                                                &mut self.selected_board_id,
                                                b.id.to_string(),
                                                format!("{} ({})", b.name, b.mcu),
                                            )
                                            .clicked()
                                        {
                                            self.serial_baud = b.default_baud;
                                            self.sync_pinout_to_board(b.id);
                                        }
                                    }
                                    ui.separator();
                                }
                            });
                    });
                });
            });
    }

    /// Slim Far-Left Activity Rail (icon-only, click active icon to collapse drawer).
    fn ui_activity_rail(&mut self, ctx: &egui::Context) {
        let dev_count = self.current_devices().len();
        let lang = self.lang;
        let palette = self.palette;

        egui::SidePanel::left("activity_rail")
            .exact_width(48.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_toolbar)
                    .inner_margin(egui::Margin::symmetric(3, 8)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    let items: [(SidebarTab, Icon, Option<usize>, &str); 6] = [
                        (
                            SidebarTab::Devices,
                            Icon::Usb,
                            Some(dev_count),
                            lang.tr("Подключённые платы (COM / UF2)", "Connected Boards (COM / UF2)"),
                        ),
                        (
                            SidebarTab::Files,
                            Icon::Folder,
                            None,
                            lang.tr("Файлы проекта", "Project Files"),
                        ),
                        (
                            SidebarTab::Libraries,
                            Icon::Package,
                            None,
                            lang.tr("Менеджер библиотек (C++ и Rust)", "Library Manager (C++ & Rust)"),
                        ),
                        (
                            SidebarTab::Toolchains,
                            Icon::Wrench,
                            None,
                            lang.tr("Тулчейны и таргеты", "Toolchains & Targets"),
                        ),
                        (
                            SidebarTab::Extensions,
                            Icon::Puzzle,
                            None,
                            lang.tr("Плагины и расширения", "Plugins & Extensions"),
                        ),
                        (
                            SidebarTab::RemoteDebug,
                            Icon::Server,
                            None,
                            lang.tr("Raspberry Pi SSH и SWD Debug", "Raspberry Pi SSH & SWD Debug"),
                        ),
                    ];

                    for (tab, icon, badge, tip) in items {
                        if !self.is_sidebar_pinned(tab) && self.temp_sidebar_tab != Some(tab) {
                            continue;
                        }
                        let is_active = self.sidebar_open && self.sidebar_tab == tab;
                        if rail_button(ui, icon, is_active, badge, &palette, tip).clicked() {
                            if is_active {
                                self.sidebar_open = false;
                                self.temp_sidebar_tab = None;
                            } else {
                                self.activate_sidebar_tab(tab);
                            }
                        }
                        ui.add_space(4.0);
                    }

                    // Bottom rail controls
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                        if rail_button(
                            ui,
                            Icon::Settings,
                            self.settings_dialog.open,
                            None,
                            &palette,
                            lang.tr("Настройки (Ctrl+,)", "Settings (Ctrl+,)"),
                        )
                        .clicked()
                        {
                            self.settings_dialog.toggle_with(&self.settings);
                        }
                        ui.add_space(4.0);
                        if rail_button(
                            ui,
                            Icon::Terminal,
                            self.bottom_open && self.bottom_tab == BottomTab::Terminal,
                            None,
                            &palette,
                            lang.tr("Терминал и AI CLI", "Embedded Terminal & AI CLI"),
                        )
                        .clicked()
                        {
                            if self.bottom_open && self.bottom_tab == BottomTab::Terminal {
                                self.bottom_open = false;
                                self.temp_bottom_tab = None;
                            } else {
                                self.activate_bottom_tab(BottomTab::Terminal);
                            }
                        }
                    });
                });
            });
    }

    fn ui_sidebar_drawer(&mut self, ctx: &egui::Context) {
        if !self.sidebar_open {
            return;
        }
        let devices = self.current_devices();
        let lang = self.lang;

        egui::SidePanel::left("sidebar_drawer")
            .resizable(true)
            .default_width(275.0)
            .min_width(205.0)
            .max_width(480.0)
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                let heading = match self.sidebar_tab {
                    SidebarTab::Devices => lang.tr("УСТРОЙСТВА", "DEVICES"),
                    SidebarTab::Files => lang.tr("ФАЙЛЫ ПРОЕКТА", "EXPLORER"),
                    SidebarTab::Libraries => lang.tr("БИБЛИОТЕКИ", "LIBRARIES"),
                    SidebarTab::Toolchains => lang.tr("ТУЛЧЕЙНЫ", "TOOLCHAINS"),
                    SidebarTab::Extensions => lang.tr("ПЛАГИНЫ", "EXTENSIONS"),
                    SidebarTab::RemoteDebug => "RASPBERRY PI / DEBUG",
                };
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(heading)
                            .strong()
                            .size(11.5)
                            .color(self.palette.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button_sized(
                            ui,
                            Icon::Close,
                            22.0,
                            &self.palette,
                            false,
                            true,
                            None,
                            lang.tr("Свернуть панель", "Collapse sidebar"),
                        )
                        .clicked()
                        {
                            self.sidebar_open = false;
                            self.temp_sidebar_tab = None;
                        }
                    });
                });
                ui.separator();

                match self.sidebar_tab {
                    SidebarTab::Devices => self.ui_devices_panel(ui, &devices),
                    SidebarTab::Files => self.ui_files_panel(ui),
                    SidebarTab::Libraries => self.ui_libraries_panel(ui),
                    SidebarTab::Toolchains => self.ui_toolchains_panel(ctx, ui),
                    SidebarTab::Extensions => self.ui_extensions_quick_panel(ctx, ui),
                    SidebarTab::RemoteDebug => self.ui_remote_debug_panel(ui),
                }
            });
    }

    fn ui_devices_panel(&mut self, ui: &mut Ui, devices: &[DetectedDevice]) {
        let lang = self.lang;
        let palette = self.palette;
        ui.horizontal(|ui| {
            ui.label(RichText::new(lang.tr("Авто-скан (2с)", "Auto-scan (2s)")).small().weak());
            if icon_button_sized(
                ui,
                Icon::Refresh,
                24.0,
                &palette,
                false,
                true,
                None,
                lang.tr("Сканировать сейчас", "Scan now"),
            )
            .clicked()
            {
                self.refresh_devices_now();
            }
        });
        ui.add_space(4.0);

        ScrollArea::vertical().show(ui, |ui| {
            if devices.is_empty() {
                ui.label(
                    RichText::new(lang.tr(
                        "Подключите Arduino по USB или Raspberry Pi Pico с зажатой кнопкой BOOTSEL.",
                        "Connect Arduino via USB or Raspberry Pi Pico holding BOOTSEL.",
                    ))
                    .small()
                    .weak(),
                );
                return;
            }
            for (idx, dev) in devices.iter().enumerate() {
                let selected = self.selected_device_idx == Some(idx);
                egui::Frame::NONE
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if selected { palette.accent } else { palette.border },
                    ))
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let color = match dev.confidence {
                                DeviceConfidence::Exact => Color32::from_rgb(95, 215, 130),
                                DeviceConfidence::UsbBridgeClone => Color32::from_rgb(240, 190, 90),
                                DeviceConfidence::UnknownSerial => palette.text_muted,
                            };
                            ui.label(RichText::new("●").color(color));
                            ui.label(RichText::new(dev.connection.display_label()).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let DeviceConnection::SerialPort(port) = &dev.connection {
                                    if icon_button_sized(
                                        ui,
                                        Icon::Console,
                                        24.0,
                                        &palette,
                                        false,
                                        true,
                                        Some(palette.accent),
                                        lang.tr("Открыть Serial Monitor", "Open Serial Monitor"),
                                    )
                                    .clicked()
                                    {
                                        self.select_device(idx, dev);
                                        self.bottom_open = true;
                                        self.bottom_tab = BottomTab::SerialMonitor;
                                        let _ = self.serial.connect(port, self.serial_baud);
                                    }
                                }
                                if icon_button_sized(
                                    ui,
                                    Icon::Check,
                                    24.0,
                                    &palette,
                                    selected,
                                    true,
                                    None,
                                    lang.tr("Выбрать устройство", "Select device"),
                                )
                                .clicked()
                                {
                                    self.select_device(idx, dev);
                                }
                            });
                        });
                        ui.label(RichText::new(&dev.display_name).size(12.5));
                        if let Some(vp) = dev.vid_pid_hex() {
                            ui.label(RichText::new(format!("VID:PID {}", vp)).small().weak());
                        }
                    });
                ui.add_space(5.0);
            }
        });
    }

    fn ui_files_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let palette = self.palette;
        if let Some(root) = self.project_root.clone() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(
                        root.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| root.display().to_string()),
                    )
                    .strong(),
                );
                if icon_button_sized(
                    ui,
                    Icon::Refresh,
                    24.0,
                    &palette,
                    false,
                    true,
                    None,
                    lang.tr("Обновить файлы", "Refresh files"),
                )
                .clicked()
                {
                    self.reload_project_files();
                }
            });
            ui.separator();
            let files = self.project_files.clone();
            ScrollArea::vertical().show(ui, |ui| {
                for file in &files {
                    let rel = file.strip_prefix(&root).unwrap_or(file).display().to_string();
                    if ui.selectable_label(false, rel).clicked() {
                        self.open_file_in_tab(file);
                    }
                }
            });
        } else {
            ui.horizontal(|ui| {
                if icon_button(
                    ui,
                    Icon::Folder,
                    &palette,
                    false,
                    true,
                    Some(palette.accent),
                    lang.tr("Открыть папку проекта", "Open project folder"),
                )
                .clicked()
                {
                    self.open_folder_dialog();
                }
                ui.label(RichText::new(lang.tr("Откройте папку или шаблон", "Open folder or template")).small().weak());
            });
            ui.separator();
            for tpl in builtin_templates() {
                if ui.selectable_label(false, tpl.name).clicked() {
                    self.load_template_in_editor(tpl.id, false);
                }
            }
        }
    }

    fn ui_libraries_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let palette = self.palette;
        let busy = self.build_rx.is_some();

        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.lib_tab, LibManagerTab::CppArduino, "C++");
            ui.selectable_value(&mut self.lib_tab, LibManagerTab::RustCrates, "Rust");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button_sized(
                    ui,
                    Icon::List,
                    24.0,
                    &palette,
                    false,
                    !self.lib_loading,
                    None,
                    lang.tr("Показать установленные библиотеки", "List installed libraries"),
                )
                .clicked()
                {
                    self.start_library_search(true);
                }
                if icon_button_sized(
                    ui,
                    Icon::FilePlus,
                    24.0,
                    &palette,
                    false,
                    !busy,
                    Some(palette.accent),
                    match self.lib_tab {
                        LibManagerTab::CppArduino => lang.tr(
                            "Установить C++ библиотеку из .ZIP архива (как в Arduino IDE)",
                            "Install C++ Arduino library from .ZIP archive",
                        ),
                        LibManagerTab::RustCrates => lang.tr(
                            "Импорт .ZIP в Rust (Rust-крейт в vendor/ ИЛИ авто-мост C/C++ -> Rust FFI)",
                            "Import .ZIP into Rust (Rust crate to vendor/ OR auto C/C++ -> Rust FFI bridge)",
                        ),
                    },
                )
                .clicked()
                {
                    self.install_library_from_zip_dialog();
                }
                if icon_button_sized(
                    ui,
                    Icon::Plus,
                    24.0,
                    &palette,
                    self.lib_show_git,
                    !busy,
                    None,
                    lang.tr("Установить библиотеку по Git URL", "Install library from Git URL"),
                )
                .clicked()
                {
                    self.lib_show_git = !self.lib_show_git;
                }
                if self.lib_tab == LibManagerTab::CppArduino
                    && icon_button_sized(
                        ui,
                        Icon::Refresh,
                        24.0,
                        &palette,
                        false,
                        !busy,
                        None,
                        lang.tr(
                            "Обновить индекс библиотек Arduino (update-index)",
                            "Update Arduino library index (update-index)",
                        ),
                    )
                    .clicked()
                {
                    if let Some(cli) = self
                        .toolchains
                        .path_of(ToolKind::ArduinoCli)
                        .map(Path::to_path_buf)
                    {
                        self.activate_bottom_tab(BottomTab::BuildLog);
                        self.build_rx = Some(spawn_update_arduino_lib_index(cli));
                    }
                }
            });
        });

        // Optional Git URL install bar
        if self.lib_show_git {
            let git_w = (ui.available_width() - 54.0).clamp(80.0, 410.0);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    TextEdit::singleline(&mut self.lib_git_url)
                        .desired_width(git_w)
                        .hint_text("https://github.com/user/repo.git"),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (icon_button_sized(
                    ui,
                    Icon::Download,
                    26.0,
                    &palette,
                    false,
                    !busy,
                    Some(palette.accent),
                    lang.tr("Установить из Git", "Install from Git URL"),
                )
                .clicked()
                    || enter)
                    && !self.lib_git_url.trim().is_empty()
                {
                    let url = self.lib_git_url.trim().to_string();
                    self.install_library_from_git(url);
                }
            });
        }

        let search_w = (ui.available_width() - 54.0).clamp(80.0, 410.0);
        ui.horizontal(|ui| {
            let resp = ui.add(
                TextEdit::singleline(&mut self.lib_query)
                    .desired_width(search_w)
                    .hint_text(match self.lib_tab {
                        LibManagerTab::CppArduino => "Servo, MFRC522, LiquidCrystal...",
                        LibManagerTab::RustCrates => "embedded-hal, embassy-rp, mfrc522...",
                    }),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (icon_button_sized(
                ui,
                Icon::Search,
                26.0,
                &palette,
                false,
                !self.lib_loading,
                Some(palette.accent),
                lang.tr("Искать библиотеки", "Search libraries"),
            )
            .clicked()
                || enter)
                && !self.lib_loading
            {
                self.start_library_search(false);
            }
        });
        if self.lib_loading {
            ui.spinner();
        }
        ui.separator();

        let results = self.lib_results.clone();
        let mut include_line: Option<String> = None;
        let mut bridge_target: Option<(PathBuf, String)> = None;
        let mut install_rust_alt: Option<String> = None;

        ScrollArea::vertical().show(ui, |ui| {
            for item in &results {
                egui::Frame::NONE
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(5.0)
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&item.name).strong());
                            ui.label(RichText::new(&item.version).small().weak());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if item.installed {
                                    if icon_button_sized(
                                        ui,
                                        Icon::Trash,
                                        24.0,
                                        &palette,
                                        false,
                                        !busy,
                                        Some(Color32::from_rgb(240, 110, 110)),
                                        lang.tr("Удалить", "Remove"),
                                    )
                                    .clicked()
                                    {
                                        self.install_or_remove_package(item, true);
                                    }
                                } else if icon_button_sized(
                                    ui,
                                    Icon::Download,
                                    24.0,
                                    &palette,
                                    false,
                                    !busy,
                                    Some(palette.accent),
                                    lang.tr("Установить", "Install"),
                                )
                                .clicked()
                                {
                                    self.install_or_remove_package(item, false);
                                }

                                // 1-click Include in active code (`#include <...>` or `use ...;`)
                                if let Some(inc) = item.includes.first() {
                                    let stmt = match item.source {
                                        ferro_core::PackageSource::RustCrate => {
                                            format!("use {}::*;\n", inc)
                                        }
                                        _ => format!("#include <{}>\n", inc),
                                    };
                                    if icon_button_sized(
                                        ui,
                                        Icon::Snippets,
                                        24.0,
                                        &palette,
                                        false,
                                        true,
                                        None,
                                        &format!(
                                            "{}: {}",
                                            lang.tr("Подключить в код", "Include in editor"),
                                            stmt.trim()
                                        ),
                                    )
                                    .clicked()
                                    {
                                        include_line = Some(stmt);
                                    }
                                }

                                // Bridge installed C++ Arduino library into Rust project via FFI (`cc` + `build.rs` + `src/ffi/`)
                                if let Some(dir) = &item.install_dir {
                                    if icon_button_sized(
                                        ui,
                                        Icon::Bolt,
                                        24.0,
                                        &palette,
                                        false,
                                        true,
                                        Some(Color32::from_rgb(245, 165, 70)),
                                        lang.tr(
                                            "Пришить эту C/C++ библиотеку к Rust-проекту (генерация build.rs + cc + FFI-обёртки)",
                                            "Bridge this C/C++ library into open Rust project (build.rs + cc + FFI wrapper)",
                                        ),
                                    )
                                    .clicked()
                                    {
                                        bridge_target = Some((dir.clone(), item.name.clone()));
                                    }
                                }
                            });
                        });
                        if !item.description.is_empty() {
                            ui.label(RichText::new(&item.description).small().weak());
                        }
                        if let Some(eq) = &item.rust_equivalent {
                            if ui
                                .small_button(
                                    RichText::new(format!("Rust crate: {}", eq))
                                        .color(palette.accent),
                                )
                                .on_hover_text(lang.tr(
                                    "Нативный Rust-аналог (embedded-hal) — нажми чтобы добавить в Cargo.toml",
                                    "Native Rust embedded-hal equivalent — click to add to Cargo.toml",
                                ))
                                .clicked()
                            {
                                install_rust_alt = Some(eq.clone());
                            }
                        }
                    });
                ui.add_space(4.0);
            }
        });

        if let Some(stmt) = include_line {
            self.prepend_include_to_active_tab(&stmt);
        }
        if let Some((dir, name)) = bridge_target {
            self.bridge_cpp_into_open_rust_project(&dir, &name);
        }
        if let Some(crate_name) = install_rust_alt {
            if let (Some(cargo), Some(root)) = (
                self.toolchains.path_of(ToolKind::Cargo).map(Path::to_path_buf),
                self.project_root.clone(),
            ) {
                self.activate_bottom_tab(BottomTab::BuildLog);
                self.build_rx = Some(spawn_add_or_remove_rust_crate(
                    cargo, root, crate_name, None, false,
                ));
            } else {
                self.status_message = lang
                    .tr(
                        "Откройте папку Rust-проекта с Cargo.toml для добавления крейта.",
                        "Open a Rust project folder with Cargo.toml first.",
                    )
                    .to_string();
            }
        }
    }

    fn prepend_include_to_active_tab(&mut self, stmt: &str) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if !tab.content.contains(stmt.trim()) {
                tab.content = format!("{}{}", stmt, tab.content);
                tab.dirty = true;
            }
            self.status_message = format!(
                "{}: {}",
                self.lang.tr("Добавлено", "Inserted"),
                stmt.trim()
            );
        }
    }

    fn install_library_from_zip_dialog(&mut self) {
        let Some(zip_path) = rfd::FileDialog::new()
            .add_filter("Library Archive (.zip)", &["zip"])
            .pick_file()
        else {
            return;
        };

        self.activate_bottom_tab(BottomTab::BuildLog);
        match self.lib_tab {
            LibManagerTab::CppArduino => {
                if let Some(cli) = self
                    .toolchains
                    .path_of(ToolKind::ArduinoCli)
                    .map(Path::to_path_buf)
                {
                    self.build_rx = Some(spawn_install_arduino_zip(cli, zip_path));
                } else {
                    self.push_build_log(true, true, "arduino-cli not found.".into());
                }
            }
            LibManagerTab::RustCrates => {
                let Some(root) = self.project_root.clone() else {
                    self.push_build_log(
                        true,
                        true,
                        self.lang
                            .tr(
                                "Откройте папку Rust-проекта с Cargo.toml перед импортом .ZIP.",
                                "Open a Rust project folder with Cargo.toml before importing .ZIP.",
                            )
                            .to_string(),
                    );
                    return;
                };
                match import_zip_into_rust_project(&zip_path, &root) {
                    Ok(RustZipImportOutcome::NativeRustCrate {
                        crate_name,
                        vendor_path,
                    }) => {
                        self.reload_project_files();
                        self.push_build_log(
                            true,
                            false,
                            format!(
                                "Импортирован Rust-крейт `{}` из ZIP в {} и добавлен в Cargo.toml!",
                                crate_name,
                                vendor_path.display()
                            ),
                        );
                        self.status_message = format!("ZIP Rust crate `{}` added!", crate_name);
                    }
                    Ok(RustZipImportOutcome::BridgedCppLibrary(report)) => {
                        self.finish_bridge_report(report);
                    }
                    Err(e) => {
                        self.push_build_log(true, true, e.clone());
                        self.status_message = e;
                    }
                }
            }
        }
    }

    fn install_library_from_git(&mut self, url: String) {
        self.activate_bottom_tab(BottomTab::BuildLog);
        match self.lib_tab {
            LibManagerTab::CppArduino => {
                if let Some(cli) = self
                    .toolchains
                    .path_of(ToolKind::ArduinoCli)
                    .map(Path::to_path_buf)
                {
                    self.build_rx = Some(spawn_install_arduino_git(cli, url));
                }
            }
            LibManagerTab::RustCrates => {
                if let (Some(cargo), Some(root)) = (
                    self.toolchains.path_of(ToolKind::Cargo).map(Path::to_path_buf),
                    self.project_root.clone(),
                ) {
                    self.build_rx = Some(spawn_install_rust_git(cargo, root, url));
                } else {
                    self.push_build_log(true, true, "Open a Rust project with Cargo.toml first.".into());
                }
            }
        }
    }

    fn bridge_cpp_into_open_rust_project(&mut self, lib_dir: &Path, lib_name: &str) {
        self.activate_bottom_tab(BottomTab::BuildLog);
        let Some(root) = self.project_root.clone() else {
            self.push_build_log(
                true,
                true,
                self.lang
                    .tr(
                        "Откройте папку Rust-проекта с Cargo.toml, чтобы пришить к нему C/C++ библиотеку.",
                        "Open a Rust project folder with Cargo.toml to bridge a C/C++ library into it.",
                    )
                    .to_string(),
            );
            return;
        };

        match bridge_cpp_dir_to_rust(lib_dir, lib_name, &root) {
            Ok(report) => self.finish_bridge_report(report),
            Err(e) => {
                self.push_build_log(true, true, e.clone());
                self.status_message = e;
            }
        }
    }

    fn finish_bridge_report(&mut self, report: ferro_core::BridgeReport) {
        self.reload_project_files();
        self.push_build_log(
            true,
            false,
            format!(
                "FFI-мост создан для `{}` -> c_libs/{}/ (C: {}, C++: {}, H: {})",
                report.lib_name,
                report.lib_ident,
                report.c_sources.len(),
                report.cpp_sources.len(),
                report.headers.len()
            ),
        );
        if report.uses_arduino_h {
            self.push_build_log(
                true,
                false,
                "Обнаружен <Arduino.h> — создан минимальный Arduino.h shim (реализуйте ferro_delay_ms/ferro_digital_write в Rust или используйте нативный embedded-hal крейт)."
                    .into(),
            );
        }
        if let Some(eq) = &report.rust_equivalent {
            self.push_build_log(
                true,
                false,
                format!("Совет: для `{}` есть чистый Rust-крейт `{}` на crates.io!", report.lib_name, eq),
            );
        }
        if let Some(rs_file) = report
            .generated_files
            .iter()
            .find(|p| p.extension().and_then(|e| e.to_str()) == Some("rs") && !p.ends_with("mod.rs") && !p.ends_with("build.rs"))
        {
            self.open_file_in_tab(rs_file);
        }
        self.status_message = format!("C/C++ -> Rust FFI bridge ready: src/ffi/{}.rs", report.lib_ident);
    }

    fn ui_toolchains_panel(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        let lang = self.lang;
        let palette = self.palette;
        let busy = self.build_rx.is_some();
        ui.horizontal(|ui| {
            if icon_button_sized(
                ui,
                Icon::Refresh,
                24.0,
                &palette,
                false,
                !self.toolchains_loading,
                None,
                lang.tr("Перепроверить тулчейны", "Re-scan toolchains"),
            )
            .clicked()
            {
                self.trigger_toolchain_scan(ctx);
            }
            if self.toolchains_loading {
                ui.spinner();
            }
        });
        ui.separator();

        ScrollArea::vertical().show(ui, |ui| {
            for tool in &self.toolchains.tools {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if tool.is_available() { "●" } else { "○" }).color(
                        if tool.is_available() {
                            Color32::from_rgb(95, 215, 130)
                        } else {
                            Color32::from_rgb(225, 110, 105)
                        },
                    ));
                    ui.label(RichText::new(tool.kind.executable_name()).strong());
                    if !tool.is_available() {
                        let act = match tool.kind {
                            ToolKind::ProbeRs => Some(ToolchainInstallAction::CargoCrate("probe-rs-tools")),
                            ToolKind::Elf2Uf2 => Some(ToolchainInstallAction::CargoCrate("elf2uf2-rs")),
                            ToolKind::Ravedude => Some(ToolchainInstallAction::CargoCrate("ravedude")),
                            ToolKind::Espflash => Some(ToolchainInstallAction::CargoCrate("espflash")),
                            ToolKind::RustAnalyzer => Some(ToolchainInstallAction::RustComponent("rust-analyzer")),
                            _ => None,
                        };
                        if let Some(a) = act {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button_sized(
                                    ui,
                                    Icon::Download,
                                    22.0,
                                    &palette,
                                    false,
                                    !busy,
                                    Some(palette.accent),
                                    tool.kind.install_hint(),
                                )
                                .clicked()
                                {
                                    self.bottom_open = true;
                                    self.bottom_tab = BottomTab::BuildLog;
                                    self.build_rx =
                                        Some(spawn_toolchain_install(self.toolchains.clone(), a));
                                }
                            });
                        }
                    }
                });
                if let Some(v) = &tool.version {
                    ui.label(RichText::new(v).small().weak());
                }
            }

            ui.separator();
            ui.label(RichText::new("Rust Targets").small().strong().color(palette.text_muted));
            for (target, label) in [
                ("thumbv6m-none-eabi", "RP2040 / Pico"),
                ("thumbv8m.main-none-eabihf", "RP2350 / Pico 2"),
                ("thumbv7em-none-eabihf", "STM32 / Uno R4"),
                ("riscv32imc-unknown-none-elf", "ESP32-C3"),
                ("aarch64-unknown-linux-gnu", "RPi ARM64 Linux"),
            ] {
                let has = self.toolchains.has_rust_target(target);
                ui.horizontal(|ui| {
                    ui.label(if has { "✓" } else { "○" });
                    ui.label(RichText::new(label).small());
                    if !has {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button_sized(
                                ui,
                                Icon::Download,
                                22.0,
                                &palette,
                                false,
                                !busy,
                                Some(palette.accent),
                                &format!("rustup target add {}", target),
                            )
                            .clicked()
                            {
                                self.bottom_open = true;
                                self.bottom_tab = BottomTab::BuildLog;
                                self.build_rx = Some(spawn_toolchain_install(
                                    self.toolchains.clone(),
                                    ToolchainInstallAction::RustTarget(target),
                                ));
                            }
                        });
                    }
                });
            }

            ui.separator();
            ui.label(RichText::new("Arduino C++ Cores").small().strong().color(palette.text_muted));
            for (core_id, label, url) in [
                ("arduino:avr", "Arduino AVR", None),
                (
                    "rp2040:rp2040",
                    "Raspberry Pi Pico",
                    Some("https://github.com/earlephilhower/arduino-pico/releases/download/global/package_rp2040_index.json"),
                ),
                (
                    "esp32:esp32",
                    "ESP32",
                    Some("https://espressif.github.io/arduino-esp32/package_esp32_index.json"),
                ),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button_sized(
                            ui,
                            Icon::Download,
                            22.0,
                            &palette,
                            false,
                            !busy,
                            Some(palette.accent),
                            &format!("arduino-cli core install {}", core_id),
                        )
                        .clicked()
                        {
                            self.bottom_open = true;
                            self.bottom_tab = BottomTab::BuildLog;
                            self.build_rx = Some(spawn_toolchain_install(
                                self.toolchains.clone(),
                                ToolchainInstallAction::ArduinoCore {
                                    core_id,
                                    extra_url: url,
                                },
                            ));
                        }
                    });
                });
            }
        });
    }

    fn ui_extensions_quick_panel(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        let lang = self.lang;
        let palette = self.palette;
        ui.horizontal(|ui| {
            if icon_button_sized(
                ui,
                Icon::Settings,
                26.0,
                &palette,
                false,
                true,
                Some(palette.accent),
                lang.tr("Управление плагинами и темами в Настройках", "Manage plugins & themes in Settings"),
            )
            .clicked()
            {
                self.settings_dialog
                    .open_with(&self.settings, Some(SettingsPage::Plugins));
            }
            if icon_button_sized(
                ui,
                Icon::Refresh,
                26.0,
                &palette,
                false,
                true,
                None,
                lang.tr("Перезагрузить плагины", "Reload plugins"),
            )
            .clicked()
            {
                self.reload_extensions(ctx);
            }
        });
        ui.separator();

        let cmds = self.extensions.enabled_commands();
        let snips = self.extensions.enabled_snippets();
        let mut cmd_to_run = None;
        let mut snip_to_insert = None;

        ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new(lang.tr("Команды плагинов", "Plugin Commands")).small().strong().color(palette.text_muted));
            for (_, cmd) in &cmds {
                if ui.selectable_label(false, &cmd.title).clicked() {
                    cmd_to_run = Some(cmd.clone());
                }
            }
            ui.separator();
            ui.label(RichText::new(lang.tr("Сниппеты", "Snippets")).small().strong().color(palette.text_muted));
            for (_, sn) in &snips {
                if ui.selectable_label(false, &sn.title).clicked() {
                    snip_to_insert = Some(sn.body.clone());
                }
            }
        });

        if let Some(c) = cmd_to_run {
            self.run_plugin_command(&c);
        }
        if let Some(body) = snip_to_insert {
            self.insert_snippet(&body);
        }
    }

    fn ui_remote_debug_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let palette = self.palette;
        let busy = self.build_rx.is_some();

        ui.horizontal(|ui| {
            ui.label(RichText::new("Raspberry Pi SSH").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button_sized(
                    ui,
                    Icon::Settings,
                    24.0,
                    &palette,
                    false,
                    true,
                    None,
                    lang.tr("Настроить профиль SSH", "Configure SSH profile"),
                )
                .clicked()
                {
                    self.settings_dialog
                        .open_with(&self.settings, Some(SettingsPage::RemoteSsh));
                }
                if icon_button_sized(
                    ui,
                    Icon::Play,
                    24.0,
                    &palette,
                    false,
                    !busy,
                    Some(Color32::from_rgb(95, 220, 130)),
                    lang.tr("Деплой и запуск на Raspberry Pi по SSH", "Deploy & run on Raspberry Pi via SSH"),
                )
                .clicked()
                {
                    if let (Some(root), Some(prof)) = (
                        self.project_root.clone(),
                        self.settings.ssh_profiles.first().cloned(),
                    ) {
                        self.bottom_open = true;
                        self.bottom_tab = BottomTab::BuildLog;
                        self.build_rx = Some(spawn_rpi_ssh_deploy(prof, root, self.active_language()));
                    }
                }
            });
        });

        if let Some(prof) = self.settings.ssh_profiles.first() {
            ui.label(
                RichText::new(format!("{}@{}:{}", prof.username, prof.host, prof.remote_dir))
                    .small()
                    .weak(),
            );
        }

        ui.separator();
        ui.label(RichText::new("SWD / probe-rs RTT").strong());
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.probe_chip).desired_width(115.0));
            if icon_button_sized(
                ui,
                Icon::Bolt,
                26.0,
                &palette,
                false,
                !busy,
                Some(palette.accent),
                lang.tr("Прошить и подключить RTT", "Flash + RTT"),
            )
            .clicked()
            {
                let root = self.project_root.clone().unwrap_or_else(|| PathBuf::from("."));
                self.bottom_open = true;
                self.bottom_tab = BottomTab::BuildLog;
                self.build_rx = Some(spawn_probe_rs_rtt(
                    self.toolchains.clone(),
                    root,
                    self.probe_chip.clone(),
                    false,
                ));
            }
            if icon_button_sized(
                ui,
                Icon::Play,
                26.0,
                &palette,
                false,
                !busy,
                None,
                lang.tr("Подключиться к RTT", "Attach RTT"),
            )
            .clicked()
            {
                let root = self.project_root.clone().unwrap_or_else(|| PathBuf::from("."));
                self.bottom_open = true;
                self.bottom_tab = BottomTab::BuildLog;
                self.build_rx = Some(spawn_probe_rs_rtt(
                    self.toolchains.clone(),
                    root,
                    self.probe_chip.clone(),
                    true,
                ));
            }
        });
    }

    fn ui_bottom_dock(&mut self, ctx: &egui::Context) {
        if !self.bottom_open {
            return;
        }
        let lang = self.lang;
        let palette = self.palette;

        let max_dock_h = (ctx.screen_rect().height() * 0.72).clamp(260.0, 680.0);
        egui::TopBottomPanel::bottom("bottom_dock")
            .resizable(true)
            .default_height(240.0)
            .min_height(140.0)
            .max_height(max_dock_h)
            .show(ctx, |ui| {
                // Icon-only bottom tab bar (respects Settings visibility + temporary search reveal!)
                ui.horizontal(|ui| {
                    let tabs: [(BottomTab, Icon, &str); 7] = [
                        (BottomTab::SerialMonitor, Icon::Console, "Serial Monitor"),
                        (
                            BottomTab::Terminal,
                            Icon::Terminal,
                            lang.tr("Терминал / AI CLI", "Terminal / AI CLI"),
                        ),
                        (BottomTab::SerialPlotter, Icon::Wave, "Serial Plotter"),
                        (
                            BottomTab::Problems,
                            Icon::Warning,
                            lang.tr("Проблемы и ошибки", "Problems & Diagnostics"),
                        ),
                        (
                            BottomTab::BuildLog,
                            Icon::Bolt,
                            lang.tr("Вывод сборки и прошивки", "Build & Flash Output"),
                        ),
                        (
                            BottomTab::Pinout,
                            Icon::Chip,
                            lang.tr("Интерактивная распиновка", "Interactive Pinout"),
                        ),
                        (
                            BottomTab::BoardsCatalog,
                            Icon::List,
                            lang.tr("Каталог плат", "Boards Catalog"),
                        ),
                    ];

                    for (tab, icon, tip) in tabs {
                        if !self.is_bottom_pinned(tab) && self.temp_bottom_tab != Some(tab) {
                            continue;
                        }
                        let active = self.bottom_tab == tab;
                        let tint = if tab == BottomTab::SerialMonitor && self.serial.is_connected()
                        {
                            Some(Color32::from_rgb(95, 220, 135))
                        } else if tab == BottomTab::Problems && !self.diagnostics.is_empty() {
                            Some(Color32::from_rgb(245, 115, 110))
                        } else {
                            None
                        };
                        if icon_button_sized(ui, icon, 28.0, &palette, active, true, tint, tip)
                            .clicked()
                        {
                            self.activate_bottom_tab(tab);
                        }
                    }

                    ui.separator();
                    let active_title = match self.bottom_tab {
                        BottomTab::SerialMonitor => "Serial Monitor",
                        BottomTab::Terminal => lang.tr("Терминал / AI CLI", "Terminal / AI CLI"),
                        BottomTab::SerialPlotter => "Serial Plotter",
                        BottomTab::Problems => lang.tr("Проблемы", "Problems"),
                        BottomTab::BuildLog => lang.tr("Вывод сборки", "Build Output"),
                        BottomTab::Pinout => lang.tr("Распиновка", "Pinout"),
                        BottomTab::BoardsCatalog => lang.tr("Каталог плат", "Boards"),
                    };
                    ui.label(RichText::new(active_title).small().strong().color(palette.text_muted));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button_sized(
                            ui,
                            Icon::Close,
                            24.0,
                            &palette,
                            false,
                            true,
                            None,
                            lang.tr("Свернуть нижнюю панель", "Hide bottom panel"),
                        )
                        .clicked()
                        {
                            self.bottom_open = false;
                            self.temp_bottom_tab = None;
                        }
                    });
                });
                ui.separator();

                let body_rect = ui.available_rect_before_wrap();
                ui.allocate_rect(body_rect, egui::Sense::hover());
                let mut body_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(body_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                body_ui.set_clip_rect(body_rect);

                match self.bottom_tab {
                    BottomTab::SerialMonitor => self.ui_serial_monitor(&mut body_ui, body_rect),
                    BottomTab::Terminal => self.ui_embedded_terminal(ctx, &mut body_ui, body_rect),
                    BottomTab::SerialPlotter => show_serial_plotter(
                        &mut body_ui,
                        &mut self.plotter,
                        self.lang,
                        &self.palette,
                        &mut self.plotter_demo_phase,
                    ),
                    BottomTab::Problems => self.ui_problems_panel(&mut body_ui, body_rect),
                    BottomTab::BuildLog => self.ui_build_log(&mut body_ui, body_rect),
                    BottomTab::Pinout => {
                        show_pinout_viewer(&mut body_ui, &mut self.pinout_board, self.lang, &self.palette)
                    }
                    BottomTab::BoardsCatalog => self.ui_boards_catalog(&mut body_ui),
                }
            });
    }

    fn ui_embedded_terminal(&mut self, ctx: &egui::Context, ui: &mut Ui, rect: egui::Rect) {
        if !self.terminal.is_running() {
            let _ = self.terminal.start(
                self.project_root
                    .as_deref()
                    .or(self.settings.last_project_dir.as_deref()),
                self.settings.mcp_port,
            );
        }
        let lang = self.lang;
        let palette = self.palette;

        let top_h = 30.0_f32;
        let bot_h = 30.0_f32;
        let gap = 5.0_f32;

        let top_rect = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
        let bot_rect = egui::Rect::from_min_size(
            egui::Pos2::new(rect.left(), rect.bottom() - bot_h),
            Vec2::new(rect.width(), bot_h),
        );
        let log_rect = egui::Rect::from_min_max(
            egui::Pos2::new(rect.left(), top_rect.bottom() + gap),
            egui::Pos2::new(rect.right(), (bot_rect.top() - gap).max(top_rect.bottom() + gap + 20.0)),
        );

        let mut top_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(top_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if icon_button_sized(
            &mut top_ui,
            Icon::Refresh,
            26.0,
            &palette,
            false,
            true,
            None,
            lang.tr("Перезапустить терминал", "Restart terminal shell"),
        )
        .clicked()
        {
            let _ = self
                .terminal
                .start(self.project_root.as_deref(), self.settings.mcp_port);
        }
        if icon_button_sized(
            &mut top_ui,
            Icon::Stop,
            26.0,
            &palette,
            false,
            true,
            Some(Color32::from_rgb(245, 115, 110)),
            lang.tr("Отправить Ctrl+C (прервать процесс)", "Send Ctrl+C (interrupt process)"),
        )
        .clicked()
        {
            let _ = self.terminal.send_ctrl_c();
        }
        if icon_button_sized(
            &mut top_ui,
            Icon::Trash,
            26.0,
            &palette,
            false,
            true,
            None,
            lang.tr("Очистить терминал", "Clear terminal"),
        )
        .clicked()
        {
            self.terminal.clear();
        }
        if icon_button_sized(
            &mut top_ui,
            Icon::Copy,
            26.0,
            &palette,
            false,
            true,
            Some(palette.accent),
            lang.tr(
                "Скопировать MCP JSON для подключения AI CLI (Claude / Cursor / Antigravity / Codex)",
                "Copy MCP JSON config for AI CLI (Claude / Cursor / Antigravity / Codex)",
            ),
        )
        .clicked()
        {
            self.copy_mcp_config_to_clipboard(ctx);
        }
        top_ui.separator();
        top_ui.label(
            RichText::new(format!(
                "{} | FERRO_MCP_URL=http://127.0.0.1:{}/mcp",
                self.terminal.shell_name(),
                self.settings.mcp_port
            ))
            .small()
            .weak(),
        );

        let cols = ((log_rect.width() / 7.5).floor() as u16).clamp(40, 240);
        let rows = ((log_rect.height() / 16.5).floor() as u16).clamp(8, 80);
        self.terminal.resize(cols, rows);

        ui.painter().rect_filled(log_rect, CornerRadius::same(4), palette.bg_editor);
        ui.painter().rect_stroke(
            log_rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, palette.border),
            egui::StrokeKind::Inside,
        );
        let lines = self.terminal.snapshot_styled_lines();
        let mut log_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(log_rect.shrink2(Vec2::new(8.0, 4.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        ScrollArea::vertical()
            .id_salt("term_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut log_ui, |ui| {
                for line in &lines {
                    let mut job = egui::text::LayoutJob::default();
                    for span in &line.spans {
                        let color = ansi_to_color32(span.fg, palette.text_primary);
                        job.append(
                            &span.text,
                            0.0,
                            egui::TextFormat {
                                font_id: FontId::monospace(12.5),
                                color,
                                ..Default::default()
                            },
                        );
                    }
                    ui.label(job);
                }
            });

        let mut bot_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bot_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let input_w = (bot_rect.width() - 42.0).max(100.0);
        let resp = bot_ui.add(
            TextEdit::singleline(&mut self.terminal_input)
                .desired_width(input_w)
                .hint_text(lang.tr(
                    "Команда CLI (ferro scan, cargo check, claude, codex, gemini...)",
                    "Run any CLI (ferro scan, cargo check, claude, codex, gemini...)",
                )),
        );
        let enter = resp.lost_focus() && bot_ui.input(|i| i.key_pressed(egui::Key::Enter));
        let send_click = icon_button_sized(
            &mut bot_ui,
            Icon::Send,
            26.0,
            &palette,
            false,
            true,
            Some(palette.accent),
            lang.tr("Выполнить команду (Enter)", "Execute command (Enter)"),
        )
        .clicked();

        if (send_click || enter) && !self.terminal_input.trim().is_empty() {
            let cmd = std::mem::take(&mut self.terminal_input);
            if !self.terminal.is_running() {
                let _ = self
                    .terminal
                    .start(self.project_root.as_deref(), self.settings.mcp_port);
            }
            if let Err(e) = self.terminal.send_command(&cmd) {
                self.status_message = e;
            }
            resp.request_focus();
        }
    }

    fn ui_serial_monitor(&mut self, ui: &mut Ui, rect: egui::Rect) {
        let lang = self.lang;
        let palette = self.palette;

        let top_h = 30.0_f32;
        let bot_h = 30.0_f32;
        let gap = 5.0_f32;

        let top_rect = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
        let bot_rect = egui::Rect::from_min_size(
            egui::Pos2::new(rect.left(), rect.bottom() - bot_h),
            Vec2::new(rect.width(), bot_h),
        );
        let log_rect = egui::Rect::from_min_max(
            egui::Pos2::new(rect.left(), top_rect.bottom() + gap),
            egui::Pos2::new(rect.right(), (bot_rect.top() - gap).max(top_rect.bottom() + gap + 20.0)),
        );

        let mut top_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(top_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        top_ui.add(
            TextEdit::singleline(&mut self.serial_port_override)
                .desired_width(96.0)
                .hint_text(if cfg!(target_os = "windows") {
                    "COM3"
                } else {
                    "/dev/ttyUSB0"
                }),
        );
        egui::ComboBox::from_id_salt("baud_combo")
            .width(82.0)
            .selected_text(self.serial_baud.to_string())
            .show_ui(&mut top_ui, |ui| {
                for &rate in STANDARD_BAUD_RATES {
                    ui.selectable_value(&mut self.serial_baud, rate, rate.to_string());
                }
            });

        if self.serial.is_connected() {
            if icon_button_sized(
                &mut top_ui,
                Icon::Stop,
                26.0,
                &palette,
                false,
                true,
                Some(Color32::from_rgb(245, 115, 115)),
                lang.tr("Отключить Serial", "Disconnect Serial"),
            )
            .clicked()
            {
                self.serial.disconnect();
            }
            if icon_button_sized(
                &mut top_ui,
                Icon::Reset,
                26.0,
                &palette,
                false,
                true,
                None,
                "DTR Reset",
            )
            .clicked()
            {
                let _ = self.serial.pulse_dtr_reset();
            }
        } else if icon_button_sized(
            &mut top_ui,
            Icon::Play,
            26.0,
            &palette,
            false,
            true,
            Some(Color32::from_rgb(100, 225, 140)),
            lang.tr("Подключить Serial", "Connect Serial"),
        )
        .clicked()
        {
            let p = self.serial_port_override.trim().to_string();
            if !p.is_empty() {
                if let Err(e) = self.serial.connect(&p, self.serial_baud) {
                    self.status_message = e.to_string();
                }
            }
        }

        if icon_button_sized(
            &mut top_ui,
            Icon::Trash,
            26.0,
            &palette,
            false,
            true,
            None,
            lang.tr("Очистить Serial", "Clear Serial"),
        )
        .clicked()
        {
            self.serial.clear();
            self.serial_ingested_count = 0;
        }

        top_ui.checkbox(&mut self.serial_autoscroll, lang.tr("Автоскролл", "Auto"));
        top_ui.checkbox(&mut self.serial_timestamps, lang.tr("Время", "Time"));
        top_ui.label(
            RichText::new(format!(
                "RX {}B · TX {}B",
                self.serial.rx_bytes(),
                self.serial.tx_bytes()
            ))
            .small()
            .weak(),
        );

        ui.painter().rect_filled(log_rect, CornerRadius::same(4), palette.bg_editor);
        ui.painter().rect_stroke(
            log_rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, palette.border),
            egui::StrokeKind::Inside,
        );
        let entries = self.serial.snapshot_logs();
        let mut log_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(log_rect.shrink2(Vec2::new(8.0, 4.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        ScrollArea::vertical()
            .id_salt("serial_log_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(self.serial_autoscroll)
            .show(&mut log_ui, |ui| {
                if entries.is_empty() {
                    ui.label(
                        RichText::new(lang.tr(
                            "Нажмите ▶ для подключения к COM-порту...",
                            "Click ▶ to connect to COM port...",
                        ))
                        .small()
                        .weak(),
                    );
                }
                for entry in &entries {
                    let (prefix, color) = match entry.direction {
                        SerialDirection::Rx => ("< ", palette.text_primary),
                        SerialDirection::Tx => ("> ", Color32::from_rgb(115, 220, 145)),
                        SerialDirection::System => ("* ", palette.text_muted),
                        SerialDirection::Error => ("! ", Color32::from_rgb(245, 115, 115)),
                    };
                    let line = if self.serial_timestamps {
                        format!("[{}] {}{}", entry.timestamp, prefix, entry.text)
                    } else {
                        format!("{}{}", prefix, entry.text)
                    };
                    ui.label(RichText::new(line).font(FontId::monospace(12.5)).color(color));
                }
            });

        let mut bot_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bot_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let serial_input_w = (bot_rect.width() - 156.0).max(100.0);
        let resp = bot_ui.add(
            TextEdit::singleline(&mut self.serial_input)
                .desired_width(serial_input_w)
                .hint_text(lang.tr("Отправить в Serial...", "Send to Serial...")),
        );
        let enter = resp.lost_focus() && bot_ui.input(|i| i.key_pressed(egui::Key::Enter));
        egui::ComboBox::from_id_salt("line_ending_combo")
            .width(96.0)
            .selected_text(self.serial_ending.label())
            .show_ui(&mut bot_ui, |ui| {
                for &ending in LineEnding::all() {
                    ui.selectable_value(&mut self.serial_ending, ending, ending.label());
                }
            });
        let clicked = icon_button_sized(
            &mut bot_ui,
            Icon::Send,
            26.0,
            &palette,
            false,
            true,
            Some(palette.accent),
            lang.tr("Отправить (Enter)", "Send (Enter)"),
        )
        .clicked();
        if (clicked || enter) && !self.serial_input.is_empty() {
            let msg = std::mem::take(&mut self.serial_input);
            if let Err(e) = self.serial.send_text(&msg, self.serial_ending) {
                self.status_message = e.to_string();
            }
            resp.request_focus();
        }
    }

    fn ui_problems_panel(&mut self, ui: &mut Ui, rect: egui::Rect) {
        let diags = self.diagnostics.clone();
        ui.painter().rect_filled(rect, CornerRadius::same(4), self.palette.bg_editor);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, self.palette.border),
            egui::StrokeKind::Inside,
        );
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(Vec2::new(8.0, 4.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        ScrollArea::vertical()
            .id_salt("problems_scroll")
            .auto_shrink([false, false])
            .show(&mut inner, |ui| {
                if diags.is_empty() {
                    ui.label(
                        RichText::new(self.lang.tr("Ошибок нет.", "No problems detected.")).weak(),
                    );
                    return;
                }
                for diag in &diags {
                    let color = match diag.severity {
                        DiagnosticSeverity::Error => Color32::from_rgb(245, 110, 110),
                        DiagnosticSeverity::Warning => Color32::from_rgb(240, 195, 95),
                        DiagnosticSeverity::Info => Color32::from_rgb(110, 185, 245),
                    };
                    if ui
                        .selectable_label(
                            false,
                            RichText::new(format!("{}:{} — {}", diag.file, diag.line, diag.message))
                                .color(color),
                        )
                        .clicked()
                    {
                        self.jump_to_diagnostic(diag);
                    }
                }
            });
    }

    fn ui_build_log(&mut self, ui: &mut Ui, rect: egui::Rect) {
        let top_h = 28.0_f32;
        let top_rect = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_h));
        let log_rect = egui::Rect::from_min_max(
            egui::Pos2::new(rect.left(), top_rect.bottom() + 4.0),
            rect.max,
        );

        let mut top_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(top_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if icon_button_sized(
            &mut top_ui,
            Icon::Trash,
            24.0,
            &self.palette,
            false,
            true,
            None,
            self.lang.tr("Очистить лог", "Clear log"),
        )
        .clicked()
        {
            self.build_logs.clear();
        }

        ui.painter().rect_filled(log_rect, CornerRadius::same(4), self.palette.bg_editor);
        ui.painter().rect_stroke(
            log_rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, self.palette.border),
            egui::StrokeKind::Inside,
        );
        let mut log_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(log_rect.shrink2(Vec2::new(8.0, 4.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        ScrollArea::vertical()
            .id_salt("build_log_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut log_ui, |ui| {
                for line in &self.build_logs {
                    let color = if line.is_error {
                        Color32::from_rgb(245, 120, 115)
                    } else if line.is_system {
                        self.palette.accent
                    } else {
                        self.palette.text_primary
                    };
                    ui.label(
                        RichText::new(format!("[{}] {}", line.timestamp, line.text))
                            .font(FontId::monospace(12.5))
                            .color(color),
                    );
                }
            });
    }

    fn ui_boards_catalog(&mut self, ui: &mut Ui) {
        ui.add(
            TextEdit::singleline(&mut self.board_filter)
                .desired_width(220.0)
                .hint_text("Arduino, Pico, RP2350, ESP32..."),
        );
        ui.add_space(4.0);
        let filter = self.board_filter.to_ascii_lowercase();
        ScrollArea::vertical()
            .id_salt("boards_catalog_scroll")
            .show(ui, |ui| {
                egui::Grid::new("boards_grid")
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.strong("Board");
                        ui.strong("MCU");
                        ui.strong("Rust target");
                        ui.strong("C++ FQBN");
                        ui.end_row();
                        for b in board_catalog() {
                            if !filter.is_empty()
                                && !b.name.to_ascii_lowercase().contains(&filter)
                                && !b.mcu.to_ascii_lowercase().contains(&filter)
                            {
                                continue;
                            }
                            if ui
                                .selectable_label(self.selected_board_id == b.id, b.name)
                                .clicked()
                            {
                                self.selected_board_id = b.id.to_string();
                                self.serial_baud = b.default_baud;
                                self.sync_pinout_to_board(b.id);
                            }
                            ui.label(b.mcu);
                            ui.label(b.rust_target.unwrap_or("—"));
                            ui.label(b.arduino_fqbn.unwrap_or("—"));
                            ui.end_row();
                        }
                    });
            });
    }

    fn ui_status_bar(&mut self, ctx: &egui::Context) {
        let palette = self.palette;
        let lang = self.lang;
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(24.0)
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_toolbar)
                    .inner_margin(egui::Margin::symmetric(10, 3)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let lang_badge = self.active_language().label();
                    ui.label(RichText::new(lang_badge).small().strong().color(palette.accent));
                    ui.separator();
                    let (ln, col) = self
                        .tabs
                        .get(self.active_tab)
                        .map(|t| line_col_from_char_idx(&t.content, self.editor_cursor_char))
                        .unwrap_or((1, 1));
                    ui.label(RichText::new(format!("Ln {}, Col {}", ln, col)).small().weak());
                    ui.separator();
                    ui.label(RichText::new(&self.status_message).small().weak());

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .selectable_label(false, RichText::new(lang.code().to_uppercase()).small())
                            .on_hover_text(lang.tr("Настройки языка", "Language settings"))
                            .clicked()
                        {
                            self.settings_dialog
                                .open_with(&self.settings, Some(SettingsPage::LanguageUi));
                        }
                        ui.separator();
                        let mcp_txt = if let Some(b) = &self.mcp_bridge {
                            format!("● MCP :{} ({})", b.port(), b.request_count())
                        } else {
                            "○ MCP".into()
                        };
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(mcp_txt).small().color(if self.mcp_bridge.is_some() {
                                    Color32::from_rgb(95, 220, 135)
                                } else {
                                    palette.text_muted
                                }),
                            )
                            .clicked()
                        {
                            self.settings_dialog
                                .open_with(&self.settings, Some(SettingsPage::McpAi));
                        }
                        ui.separator();
                        if ui
                            .selectable_label(false, RichText::new(&self.lsp_status).small().weak())
                            .on_hover_text("Ctrl+Space")
                            .clicked()
                        {
                            self.request_lsp_completions();
                        }
                        if !self.bottom_open {
                            ui.separator();
                            if ui
                                .selectable_label(false, RichText::new("▲ Dock").small())
                                .clicked()
                            {
                                self.bottom_open = true;
                            }
                        }
                    });
                });
            });
    }

    fn ui_code_editor(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let palette = self.palette;
        let snippets = self.extensions.enabled_snippets();

        egui::CentralPanel::default().show(ctx, |ui| {
            let mut close_idx: Option<usize> = None;
            let mut snippet_to_insert: Option<String> = None;

            ui.horizontal(|ui| {
                for (idx, tab) in self.tabs.iter().enumerate() {
                    let dirty_mark = if tab.dirty { " •" } else { "" };
                    let label = format!("{}{}", tab.title, dirty_mark);
                    if ui.selectable_label(self.active_tab == idx, label).clicked() {
                        self.active_tab = idx;
                    }
                    if self.tabs.len() > 1
                        && icon_button_sized(
                            ui,
                            Icon::Close,
                            18.0,
                            &palette,
                            false,
                            true,
                            None,
                            lang.tr("Закрыть вкладку", "Close tab"),
                        )
                        .clicked()
                    {
                        close_idx = Some(idx);
                    }
                    ui.separator();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button_sized(
                        ui,
                        Icon::Plus,
                        22.0,
                        &palette,
                        false,
                        true,
                        None,
                        lang.tr("Увеличить шрифт", "Increase font size"),
                    )
                    .clicked()
                    {
                        self.settings.editor_font_size =
                            (self.settings.editor_font_size + 1.0).min(24.0);
                        let _ = self.settings.save();
                    }
                    if icon_button_sized(
                        ui,
                        Icon::Minus,
                        22.0,
                        &palette,
                        false,
                        true,
                        None,
                        lang.tr("Уменьшить шрифт", "Decrease font size"),
                    )
                    .clicked()
                    {
                        self.settings.editor_font_size =
                            (self.settings.editor_font_size - 1.0).max(10.0);
                        let _ = self.settings.save();
                    }

                    // Snippets icon popup
                    let sn_btn = icon_button_sized(
                        ui,
                        Icon::Snippets,
                        24.0,
                        &palette,
                        false,
                        true,
                        None,
                        lang.tr("Вставить сниппет", "Insert snippet"),
                    );
                    let sn_popup = ui.make_persistent_id("snippets_popup");
                    if sn_btn.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(sn_popup));
                    }
                    egui::popup_below_widget(
                        ui,
                        sn_popup,
                        &sn_btn,
                        egui::PopupCloseBehavior::CloseOnClick,
                        |ui| {
                            ui.set_min_width(220.0);
                            for (_, sn) in &snippets {
                                if ui.button(&sn.title).clicked() {
                                    snippet_to_insert = Some(sn.body.clone());
                                }
                            }
                        },
                    );

                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        egui::ComboBox::from_id_salt("tab_lang_switch")
                            .width(105.0)
                            .selected_text(tab.language.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut tab.language,
                                    ProjectLanguage::Rust,
                                    ProjectLanguage::Rust.label(),
                                );
                                ui.selectable_value(
                                    &mut tab.language,
                                    ProjectLanguage::Cpp,
                                    ProjectLanguage::Cpp.label(),
                                );
                            });
                    }
                });
            });

            if let Some(idx) = close_idx {
                self.tabs.remove(idx);
                if self.active_tab >= self.tabs.len() {
                    self.active_tab = self.tabs.len().saturating_sub(1);
                }
            }
            if let Some(body) = snippet_to_insert {
                self.insert_snippet(&body);
            }
            ui.separator();

            // Find & Replace Bar (Ctrl+F / Ctrl+H)
            if self.show_find_bar {
                let matches = self
                    .tabs
                    .get(self.active_tab)
                    .map(|t| find_all_matches(&t.content, &self.find_query, self.find_case_sensitive))
                    .unwrap_or_default();
                let match_count = matches.len();
                if match_count > 0 && self.find_match_idx >= match_count {
                    self.find_match_idx = 0;
                }

                let mut jump_to_match: Option<(usize, usize)> = None;
                let mut do_replace_one = false;
                let mut do_replace_all = false;

                egui::Frame::NONE
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let r = ui.add(
                                TextEdit::singleline(&mut self.find_query)
                                    .desired_width(210.0)
                                    .hint_text(lang.tr("Найти в файле...", "Find in file...")),
                            );
                            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            ui.label(
                                RichText::new(if match_count == 0 {
                                    "0/0".into()
                                } else {
                                    format!("{}/{}", self.find_match_idx + 1, match_count)
                                })
                                .small()
                                .weak(),
                            );
                            if ui.small_button("▲").clicked() && match_count > 0 {
                                self.find_match_idx = if self.find_match_idx == 0 {
                                    match_count - 1
                                } else {
                                    self.find_match_idx - 1
                                };
                                jump_to_match = Some(matches[self.find_match_idx]);
                            }
                            if (ui.small_button("▼").clicked() || enter) && match_count > 0 {
                                self.find_match_idx = (self.find_match_idx + 1) % match_count;
                                jump_to_match = Some(matches[self.find_match_idx]);
                            }
                            ui.toggle_value(&mut self.find_case_sensitive, "Aa")
                                .on_hover_text(lang.tr("Учитывать регистр", "Match case"));
                            ui.toggle_value(&mut self.show_replace_row, "⇄")
                                .on_hover_text(lang.tr("Показать замену (Ctrl+H)", "Toggle replace (Ctrl+H)"));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button_sized(ui, Icon::Close, 22.0, &palette, false, true, None, "Esc")
                                    .clicked()
                                {
                                    self.show_find_bar = false;
                                }
                            });
                        });

                        if self.show_replace_row {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    TextEdit::singleline(&mut self.replace_query)
                                        .desired_width(210.0)
                                        .hint_text(lang.tr("Заменить на...", "Replace with...")),
                                );
                                if ui.small_button(lang.tr("Заменить", "Replace")).clicked()
                                    && match_count > 0
                                {
                                    do_replace_one = true;
                                }
                                if ui.small_button(lang.tr("Все", "All")).clicked() && match_count > 0
                                {
                                    do_replace_all = true;
                                }
                            });
                        }
                    });
                ui.add_space(4.0);

                if let Some((start_c, _)) = jump_to_match {
                    self.pending_cursor_char = Some(start_c);
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        let (ln, _) = line_col_from_char_idx(&tab.content, start_c);
                        tab.highlighted_line = Some(ln);
                    }
                }
                if do_replace_one && match_count > 0 {
                    let (s, e) = matches[self.find_match_idx];
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        tab.content = replace_char_range(&tab.content, s, e, &self.replace_query);
                        tab.dirty = true;
                        self.pending_cursor_char = Some(s + self.replace_query.chars().count());
                    }
                }
                if do_replace_all && !self.find_query.is_empty() {
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        let mut updated = tab.content.clone();
                        for &(s, e) in matches.iter().rev() {
                            updated = replace_char_range(&updated, s, e, &self.replace_query);
                        }
                        tab.content = updated;
                        tab.dirty = true;
                    }
                }
            }

            // Signature Hint bar (when cursor is inside a function call like digitalWrite(...))
            if let Some(hint) = &self.intellisense.signature_hint {
                egui::Frame::NONE
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("ƒ")
                                    .strong()
                                    .color(palette.accent),
                            );
                            ui.label(
                                RichText::new(hint.signature)
                                    .font(FontId::monospace(12.0))
                                    .color(palette.text_primary),
                            );
                        });
                    });
                ui.add_space(3.0);
            }

            // Intercept keyboard navigation for the open IntelliSense popup BEFORE TextEdit sees it
            let mut accept_completion_idx: Option<usize> = None;
            if self.intellisense.open && !self.intellisense.suggestions.is_empty() {
                let nav = ui.ctx().input_mut(|i| {
                    if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                        Some(1i8)
                    } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                        Some(-1i8)
                    } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
                        || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    {
                        Some(2i8)
                    } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                        Some(3i8)
                    } else {
                        None
                    }
                });
                match nav {
                    Some(1) => self.intellisense.move_selection(1),
                    Some(-1) => self.intellisense.move_selection(-1),
                    Some(2) => accept_completion_idx = Some(self.intellisense.selected),
                    Some(3) => self.intellisense.close(),
                    _ => {}
                }
            }
            if let Some(idx) = accept_completion_idx {
                self.accept_intellisense(idx);
            }

            // Debounced live LSP document sync (300ms after typing) for continuous diagnostics
            let now = ui.ctx().input(|i| i.time);
            if self.intellisense.lsp_dirty && now - self.intellisense.last_change_time > 0.30 {
                self.intellisense.lsp_dirty = false;
                if self.settings.lsp_enabled {
                    self.ensure_lsp_for_active_tab();
                    if let (Some(client), Some(tab)) =
                        (&mut self.lsp_client, self.tabs.get(self.active_tab))
                    {
                        if let Some(p) = &tab.path {
                            let _ = client.did_change(p, &tab.content);
                        }
                    }
                }
            }

            let font_size = self.settings.editor_font_size;
            let active_tab_path = self
                .tabs
                .get(self.active_tab)
                .and_then(|t| t.path.clone());
            let diag_lines: std::collections::HashSet<usize> = self
                .diagnostics
                .iter()
                .filter(|d| {
                    active_tab_path.as_ref().is_some_and(|p| {
                        let p_str = p.display().to_string();
                        d.file.eq_ignore_ascii_case(&p_str)
                            || p.file_name()
                                .and_then(|n| n.to_str())
                                .is_some_and(|n| d.file.ends_with(n))
                    })
                })
                .map(|d| d.line)
                .collect();

            let Some(tab) = self.tabs.get_mut(self.active_tab) else {
                return;
            };
            let code_lang = tab.language;
            let hl_line = tab.highlighted_line;
            let syntax_palette = palette.syntax;

            let line_count = tab.content.lines().count().max(1);
            let mut gutter = String::with_capacity(line_count * 6);
            for n in 1..=line_count {
                if diag_lines.contains(&n) {
                    gutter.push_str(&format!("!{:>3}\n", n));
                } else if hl_line == Some(n) {
                    gutter.push_str(&format!(">{:>3}\n", n));
                } else {
                    gutter.push_str(&format!("{:>4}\n", n));
                }
            }

            let avail_h = ui.available_height();
            let avail_w = ui.available_width();
            let mono_font = FontId::monospace(font_size);
            let row_height = ui.fonts(|f| f.row_height(&mono_font)).max(1.0);
            let editor_min_h = (avail_h - 4.0).max(120.0);
            let avail_rows = ((editor_min_h - 8.0).max(row_height) / row_height)
                .floor()
                .max(1.0) as usize;
            let editor_id = egui::Id::new(("ferro_code_edit", self.active_tab));
            let pending_cursor = self.pending_cursor_char.take();

            let mut text_changed = false;
            let mut cursor_moved = false;
            let mut editor_lost_focus = false;

            ScrollArea::both()
                .id_salt("code_editor_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(gutter)
                                    .font(mono_font.clone())
                                    .color(palette.text_muted),
                            )
                            .selectable(false),
                        );
                        let mut layouter = move |ui: &Ui, text: &str, _wrap_width: f32| {
                            let job = highlight_code(text, code_lang, font_size, syntax_palette);
                            ui.fonts(|f| f.layout_job(job))
                        };
                        let editor_w = (avail_w - 56.0).max(200.0);
                        let mut output = TextEdit::multiline(&mut tab.content)
                            .id(editor_id)
                            .font(mono_font)
                            .code_editor()
                            .desired_rows(avail_rows)
                            .desired_width(f32::INFINITY)
                            .min_size(Vec2::new(editor_w, editor_min_h))
                            .lock_focus(true)
                            .layouter(&mut layouter)
                            .show(ui);

                        if let Some(target_char) = pending_cursor {
                            let ccursor = egui::text::CCursor::new(target_char);
                            output
                                .state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::one(ccursor)));
                            output.state.store(ui.ctx(), output.response.id);
                            output.response.request_focus();
                            self.editor_cursor_char = target_char;
                        } else if let Some(range) = output.cursor_range {
                            let idx = range.primary.ccursor.index;
                            if idx != self.editor_cursor_char {
                                cursor_moved = true;
                            }
                            self.editor_cursor_char = idx;
                            // Track exact pixel position right below the live cursor for IntelliSense popup
                            let caret = output.galley.pos_from_cursor(&range.primary);
                            self.intellisense.anchor_pos = Some(
                                output.galley_pos + Vec2::new(caret.min.x, caret.max.y),
                            );
                        }

                        if output.response.changed() {
                            tab.dirty = true;
                            tab.highlighted_line = None;
                            text_changed = true;
                        }
                        if output.response.lost_focus() {
                            editor_lost_focus = true;
                        }
                    });
                });

            if text_changed {
                self.intellisense.lsp_items.clear();
                self.intellisense.lsp_dirty = true;
                self.intellisense.last_change_time = now;
                self.refresh_intellisense(false, true);
            } else if cursor_moved {
                if let Some(tab) = self.tabs.get(self.active_tab) {
                    self.intellisense.signature_hint =
                        extract_signature_hint(&tab.content, self.editor_cursor_char, tab.language);
                }
                if self.intellisense.open
                    && self
                        .intellisense
                        .last_trigger_char
                        .is_some_and(|prev| prev != self.editor_cursor_char)
                {
                    self.intellisense.close();
                }
            }

            // Render floating VS Code-style IntelliSense popup anchored at the live cursor
            if self.intellisense.open && !self.intellisense.suggestions.is_empty() {
                let anchor = self
                    .intellisense
                    .anchor_pos
                    .unwrap_or_else(|| ui.min_rect().left_top() + Vec2::new(90.0, 60.0));
                if let Some(clicked_idx) = show_completion_popup(
                    ui.ctx(),
                    anchor,
                    &palette,
                    &self.intellisense.suggestions,
                    self.intellisense.selected,
                ) {
                    self.accept_intellisense(clicked_idx);
                } else if editor_lost_focus {
                    // Close popup if user clicked away somewhere else (not on a popup item)
                    let pointer_clicked = ui.ctx().input(|i| i.pointer.any_click());
                    if pointer_clicked {
                        self.intellisense.close();
                    }
                }
            }
        });
    }

    fn ui_project_search_modal(&mut self, ctx: &egui::Context) {
        if !self.show_project_search {
            return;
        }
        let lang = self.lang;
        let mut open = self.show_project_search;
        let mut jump_target: Option<(PathBuf, usize)> = None;

        egui::Window::new(lang.tr("Поиск по проекту (Ctrl+Shift+F)", "Find in Project (Ctrl+Shift+F)"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(620.0)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 64.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        TextEdit::singleline(&mut self.project_search_query)
                            .desired_width((ui.available_width() - 40.0).max(200.0))
                            .hint_text(lang.tr("Текст для поиска во всех файлах проекта...", "Search across all project files...")),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if icon_button_sized(
                        ui,
                        Icon::Search,
                        26.0,
                        &self.palette,
                        false,
                        true,
                        Some(self.palette.accent),
                        lang.tr("Искать", "Search"),
                    )
                    .clicked()
                        || enter
                    {
                        self.project_search_hits = search_project_files(
                            &self.project_files,
                            &self.project_search_query,
                            self.find_case_sensitive,
                        );
                    }
                });
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "{}: {}",
                        lang.tr("Найдено совпадений", "Matches"),
                        self.project_search_hits.len()
                    ))
                    .small()
                    .weak(),
                );
                ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    let root = self.project_root.clone();
                    for hit in &self.project_search_hits {
                        let rel = root
                            .as_ref()
                            .and_then(|r| hit.file.strip_prefix(r).ok())
                            .unwrap_or(&hit.file)
                            .display()
                            .to_string();
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(format!("{}:{}  —  {}", rel, hit.line, hit.preview))
                                    .font(FontId::monospace(12.0)),
                            )
                            .clicked()
                        {
                            jump_target = Some((hit.file.clone(), hit.line));
                        }
                    }
                });
            });

        self.show_project_search = open;
        if let Some((path, line)) = jump_target {
            self.open_file_in_tab(&path);
            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                tab.highlighted_line = Some(line);
                self.pending_cursor_char = Some(char_idx_of_line(&tab.content, line));
            }
            self.show_project_search = false;
        }
    }

    fn open_example_sketch(&mut self, dir: &Path) {
        self.set_project_root(dir.to_path_buf());
        if let Some(ino) = self
            .project_files
            .iter()
            .find(|p| {
                matches!(
                    p.extension().and_then(|e| e.to_str()),
                    Some("ino") | Some("cpp") | Some("rs")
                )
            })
            .cloned()
        {
            self.open_file_in_tab(&ino);
        }
    }

    fn apply_editor_line_op(&mut self, op: fn(&str, usize) -> (String, usize)) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            let (new_text, new_cursor) = op(&tab.content, self.editor_cursor_char);
            tab.content = new_text;
            tab.dirty = true;
            self.pending_cursor_char = Some(new_cursor);
        }
    }

    fn dispatch_hotkeys(&mut self, ctx: &egui::Context) {
        // Don't intercept shortcuts while recording a new hotkey in Settings!
        if self.settings_dialog.open && self.settings_dialog.recording_hotkey.is_some() {
            return;
        }

        let kb = self.settings.keybindings.clone();
        let triggered: Option<ActionId> = ctx.input(|input| {
            if input.key_pressed(egui::Key::F1) {
                return Some(ActionId::CommandPalette);
            }
            for &action in ActionId::all() {
                if chord_pressed(input, &kb.get(action)) {
                    return Some(action);
                }
            }
            None
        });

        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if esc {
            self.show_command_palette = false;
            self.intellisense.close();
            self.show_find_bar = false;
            self.show_project_search = false;
            self.settings_dialog.open = false;
        }

        let Some(action) = triggered else {
            return;
        };

        match action {
            ActionId::SaveFile => self.save_active_tab(),
            ActionId::FindInFile => {
                self.show_find_bar = true;
                self.show_replace_row = false;
            }
            ActionId::ReplaceInFile => {
                self.show_find_bar = true;
                self.show_replace_row = true;
            }
            ActionId::FindInProject => {
                self.show_project_search = true;
            }
            ActionId::CommandPalette => {
                self.show_command_palette = !self.show_command_palette;
                self.palette_query.clear();
            }
            ActionId::OpenSettings => {
                self.settings_dialog.toggle_with(&self.settings);
            }
            ActionId::ToggleFullscreen => {
                self.is_fullscreen = !self.is_fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.is_fullscreen));
            }
            ActionId::VerifyProject => self.trigger_verify_or_upload(false),
            ActionId::UploadFlash => self.trigger_verify_or_upload(true),
            ActionId::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
                if !self.sidebar_open {
                    self.temp_sidebar_tab = None;
                }
            }
            ActionId::ToggleBottomDock => {
                self.bottom_open = !self.bottom_open;
                if !self.bottom_open {
                    self.temp_bottom_tab = None;
                }
            }
            ActionId::ToggleTerminal => {
                if self.bottom_open && self.bottom_tab == BottomTab::Terminal {
                    self.bottom_open = false;
                    self.temp_bottom_tab = None;
                } else {
                    self.activate_bottom_tab(BottomTab::Terminal);
                }
            }
            ActionId::LspComplete => self.request_lsp_completions(),
            ActionId::DuplicateLine => self.apply_editor_line_op(duplicate_line),
            ActionId::DeleteLine => self.apply_editor_line_op(delete_line),
            ActionId::MoveLineUp => self.apply_editor_line_op(move_line_up),
            ActionId::MoveLineDown => self.apply_editor_line_op(move_line_down),
            ActionId::ToggleComment => self.apply_editor_line_op(toggle_line_comment),
            ActionId::CloseTab => {
                if self.tabs.len() > 1 {
                    self.tabs.remove(self.active_tab);
                    if self.active_tab >= self.tabs.len() {
                        self.active_tab = self.tabs.len().saturating_sub(1);
                    }
                }
            }
            ActionId::NextTab => {
                if self.tabs.len() > 1 {
                    self.active_tab = (self.active_tab + 1) % self.tabs.len();
                }
            }
            ActionId::ZoomIn => {
                self.settings.editor_font_size = (self.settings.editor_font_size + 1.0).min(24.0);
                let _ = self.settings.save();
            }
            ActionId::ZoomOut => {
                self.settings.editor_font_size = (self.settings.editor_font_size - 1.0).max(10.0);
                let _ = self.settings.save();
            }
        }
    }

    fn ui_command_palette(&mut self, ctx: &egui::Context) {
        if !self.show_command_palette {
            return;
        }
        let lang = self.lang;
        let mut open = self.show_command_palette;
        let mut run_theme = None;
        let mut run_cmd = None;
        let mut insert_snip = None;
        let mut act = None;
        let mut open_sidebar_tab: Option<SidebarTab> = None;
        let mut open_bottom_tab: Option<BottomTab> = None;

        egui::Window::new(lang.tr("Палитра команд", "Command Palette"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(540.0)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 56.0])
            .show(ctx, |ui| {
                let resp = ui.add(
                    TextEdit::singleline(&mut self.palette_query)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.tr(
                            "Поиск панелей (включая скрытые), команд, тем, плагинов...",
                            "Search panels (including hidden), commands, themes, plugins...",
                        )),
                );
                resp.request_focus();
                ui.separator();

                let q = self.palette_query.to_ascii_lowercase();
                let hidden_tag = lang.tr(" (скрыто — временно показать)", " (hidden — show temporarily)");

                ScrollArea::vertical().max_height(350.0).show(ui, |ui| {
                    // Left Sidebar Panels (always discoverable even when hidden in Settings!)
                    let side_items: [(SidebarTab, &str); 6] = [
                        (SidebarTab::Devices, lang.tr("Панель: Подключённые платы (COM / UF2)", "Panel: Connected Devices (COM / UF2)")),
                        (SidebarTab::Files, lang.tr("Панель: Файлы проекта", "Panel: Project Explorer")),
                        (SidebarTab::Libraries, lang.tr("Панель: Менеджер библиотек (C++ / Rust)", "Panel: Library Manager (C++ / Rust)")),
                        (SidebarTab::Toolchains, lang.tr("Панель: Тулчейны и таргеты", "Panel: Toolchains & Targets")),
                        (SidebarTab::Extensions, lang.tr("Панель: Плагины и сниппеты", "Panel: Plugins & Snippets")),
                        (SidebarTab::RemoteDebug, lang.tr("Панель: Raspberry Pi SSH и Debug", "Panel: Raspberry Pi SSH & Debug")),
                    ];
                    for (tab, base_lbl) in side_items {
                        let pinned = self.is_sidebar_pinned(tab);
                        let lbl = if pinned {
                            base_lbl.to_string()
                        } else {
                            format!("{}{}", base_lbl, hidden_tag)
                        };
                        if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, lbl).clicked() {
                                open_sidebar_tab = Some(tab);
                            }
                        }
                    }

                    // Bottom Dock Tabs (always discoverable even when hidden in Settings!)
                    let bottom_items: [(BottomTab, &str); 7] = [
                        (BottomTab::SerialMonitor, lang.tr("Нижняя панель: Serial Monitor", "Dock: Serial Monitor")),
                        (BottomTab::Terminal, lang.tr("Нижняя панель: Терминал / AI CLI", "Dock: Terminal / AI CLI")),
                        (BottomTab::SerialPlotter, lang.tr("Нижняя панель: Serial Plotter", "Dock: Serial Plotter")),
                        (BottomTab::Problems, lang.tr("Нижняя панель: Проблемы и ошибки", "Dock: Problems & Diagnostics")),
                        (BottomTab::BuildLog, lang.tr("Нижняя панель: Вывод сборки", "Dock: Build & Flash Output")),
                        (BottomTab::Pinout, lang.tr("Нижняя панель: Распиновка плат (Pinout)", "Dock: Pinout Viewer")),
                        (BottomTab::BoardsCatalog, lang.tr("Нижняя панель: Каталог плат", "Dock: Boards Catalog")),
                    ];
                    for (tab, base_lbl) in bottom_items {
                        let pinned = self.is_bottom_pinned(tab);
                        let lbl = if pinned {
                            base_lbl.to_string()
                        } else {
                            format!("{}{}", base_lbl, hidden_tag)
                        };
                        if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, lbl).clicked() {
                                open_bottom_tab = Some(tab);
                            }
                        }
                    }

                    // Core actions
                    for (id, label) in [
                        ("verify", lang.tr("Сборка: Проверить проект", "Build: Verify Project")),
                        ("upload", lang.tr("Сборка: Прошить устройство", "Build: Flash Device")),
                        ("settings", lang.tr("Открыть настройки (Ctrl+,)", "Open Settings (Ctrl+,)")),
                        ("panels_cfg", lang.tr("Настройки: Панели и видимость элементов", "Settings: Panels & Visibility")),
                        ("mcp", lang.tr("AI / MCP: Настройки и конфиг", "AI / MCP: Settings & Config")),
                        ("lang_ru", "Language: Русский"),
                        ("lang_en", "Language: English"),
                    ] {
                        if q.is_empty() || label.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, label).clicked() {
                                act = Some(id);
                            }
                        }
                    }
                    for theme in &self.extensions.themes {
                        let lbl = format!("Theme: {}", theme.name);
                        if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, lbl).clicked() {
                                run_theme = Some(theme.id.clone());
                            }
                        }
                    }
                    for (pname, cmd) in self.extensions.enabled_commands() {
                        let lbl = format!("[{}] {}", pname, cmd.title);
                        if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, lbl).clicked() {
                                run_cmd = Some(cmd);
                            }
                        }
                    }
                    for (_, sn) in self.extensions.enabled_snippets() {
                        let lbl = format!("Snippet: {}", sn.title);
                        if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, lbl).clicked() {
                                insert_snip = Some(sn.body);
                            }
                        }
                    }
                });
            });

        self.show_command_palette = open;
        if let Some(tab) = open_sidebar_tab {
            self.activate_sidebar_tab(tab);
            self.show_command_palette = false;
        }
        if let Some(tab) = open_bottom_tab {
            self.activate_bottom_tab(tab);
            self.show_command_palette = false;
        }
        if let Some(tid) = run_theme {
            self.apply_theme(ctx, &tid);
            self.show_command_palette = false;
        }
        if let Some(c) = run_cmd {
            self.run_plugin_command(&c);
            self.show_command_palette = false;
        }
        if let Some(b) = insert_snip {
            self.insert_snippet(&b);
            self.show_command_palette = false;
        }
        if let Some(a) = act {
            self.show_command_palette = false;
            match a {
                "verify" => self.trigger_verify_or_upload(false),
                "upload" => self.trigger_verify_or_upload(true),
                "settings" => self.settings_dialog.open_with(&self.settings, None),
                "panels_cfg" => {
                    self.settings_dialog
                        .open_with(&self.settings, Some(SettingsPage::Panels));
                }
                "mcp" => {
                    self.settings_dialog
                        .open_with(&self.settings, Some(SettingsPage::McpAi));
                }
                "lang_ru" => self.set_language_pref(LanguagePreference::Ru),
                "lang_en" => self.set_language_pref(LanguagePreference::En),
                _ => {}
            }
        }
    }
}

impl eframe::App for FerroApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_tasks(ctx);

        if self.serial.is_connected()
            || self.build_rx.is_some()
            || self.lib_loading
            || self.mcp_bridge.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        self.dispatch_hotkeys(ctx);

        self.ui_top_command_bar(ctx);
        self.ui_status_bar(ctx);
        self.ui_activity_rail(ctx);
        self.ui_sidebar_drawer(ctx);
        self.ui_bottom_dock(ctx);
        self.ui_code_editor(ctx);
        self.ui_command_palette(ctx);
        self.ui_project_search_modal(ctx);

        // Render `dpxrs-ws`-style searchable multi-page Settings view on top (Apply / Save / Cancel)
        let mcp_running = self.mcp_bridge.is_some();
        let mcp_reqs = self
            .mcp_bridge
            .as_ref()
            .map(McpBridgeServer::request_count)
            .unwrap_or(0);
        let actions = show_settings_view(
            ctx,
            &mut self.settings_dialog,
            &self.settings,
            &self.extensions,
            self.lang,
            &self.palette,
            mcp_running,
            mcp_reqs,
        );
        if let Some(committed) = actions.commit_draft {
            self.commit_settings_draft(ctx, committed);
        }
        if actions.close {
            self.settings_dialog.open = false;
        }
        if actions.copy_mcp_config {
            self.copy_mcp_config_to_clipboard(ctx);
        }
        if actions.reload_extensions {
            self.reload_extensions(ctx);
        }
        if actions.import_theme_json {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("FerroIDE Theme JSON", &["json"])
                .pick_file()
            {
                let dest = AppSettings::user_themes_dir().join(
                    path.file_name()
                        .unwrap_or_else(|| std::ffi::OsStr::new("custom-theme.json")),
                );
                if std::fs::copy(&path, &dest).is_ok() {
                    self.reload_extensions(ctx);
                }
            }
        }
        if actions.install_plugin_json {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("FerroIDE Plugin JSON", &["json"])
                .pick_file()
            {
                if ExtensionRegistry::install_plugin_file(&path).is_ok() {
                    self.reload_extensions(ctx);
                }
            }
        }
        if let Some(pid) = actions.scaffold_plugin {
            if let Ok(path) = ExtensionRegistry::scaffold_sample_plugin(&pid) {
                self.reload_extensions(ctx);
                self.open_file_in_tab(&path);
                self.settings_dialog.open = false;
            }
        }
        if let Some(p) = actions.open_file {
            self.open_file_in_tab(&p);
        }
    }
}

fn ansi_to_color32(c: AnsiColor, default_fg: Color32) -> Color32 {
    match c {
        AnsiColor::Default => default_fg,
        AnsiColor::Black => Color32::from_rgb(70, 75, 85),
        AnsiColor::Red => Color32::from_rgb(235, 95, 95),
        AnsiColor::Green => Color32::from_rgb(100, 215, 130),
        AnsiColor::Yellow => Color32::from_rgb(235, 200, 95),
        AnsiColor::Blue => Color32::from_rgb(95, 165, 245),
        AnsiColor::Magenta => Color32::from_rgb(205, 130, 235),
        AnsiColor::Cyan => Color32::from_rgb(90, 210, 225),
        AnsiColor::White => Color32::from_rgb(225, 230, 238),
        AnsiColor::BrightBlack => Color32::from_rgb(125, 135, 150),
        AnsiColor::BrightRed => Color32::from_rgb(255, 125, 125),
        AnsiColor::BrightGreen => Color32::from_rgb(130, 240, 155),
        AnsiColor::BrightYellow => Color32::from_rgb(255, 225, 120),
        AnsiColor::BrightBlue => Color32::from_rgb(130, 195, 255),
        AnsiColor::BrightMagenta => Color32::from_rgb(230, 160, 255),
        AnsiColor::BrightCyan => Color32::from_rgb(130, 235, 245),
        AnsiColor::BrightWhite => Color32::WHITE,
    }
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 4 || out.len() > 300 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') || name_str == "target" || name_str == "node_modules" {
            continue;
        }
        if path.is_dir() {
            collect_files(&path, out, depth + 1);
        } else {
            out.push(path);
        }
    }
}
