use crate::highlight::highlight_code;
use crate::pinout_ui::{show_pinout_viewer, PinoutBoard};
use crate::plotter_ui::show_serial_plotter;
use crate::theme_ui::UiPalette;
use chrono::Local;
use egui::{Color32, FontId, RichText, ScrollArea, TextEdit, Ui};
use ferro_core::board::{board_catalog, find_board_by_id};
use ferro_core::project::{builtin_templates, create_project_from_template};
use ferro_core::serial::STANDARD_BAUD_RATES;
use ferro_core::{
    list_installed_arduino_libs, list_project_rust_deps, search_arduino_libs, search_rust_crates,
    spawn_add_or_remove_rust_crate, spawn_build_or_flash, spawn_install_arduino_lib,
    spawn_probe_rs_rtt, spawn_rpi_ssh_deploy, spawn_toolchain_install, AppSettings, BoardFamily,
    BuildRequest, CompilerDiagnostic, DetectedDevice, DeviceConfidence, DeviceConnection,
    DeviceScanner, DiagnosticParser, DiagnosticSeverity, ExtensionRegistry, LanguagePreference,
    LineEnding, LspClient, LspCompletionItem, LspEvent, PackageItem, PlotterBuffer,
    ProjectLanguage, RunnerEvent, SerialDirection, SerialMonitor, TaskRunner,
    ToolchainInstallAction, ToolKind, ToolchainReport, ToolchainScanner, UiLanguage,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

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
    // Persistent settings, i18n, theme & extensions
    settings: AppSettings,
    lang: UiLanguage,
    extensions: ExtensionRegistry,
    palette: UiPalette,
    active_theme_is_light: bool,

    // Hardware & toolchains
    devices: Arc<Mutex<Vec<DetectedDevice>>>,
    selected_device_idx: Option<usize>,
    selected_board_id: String,
    toolchains: ToolchainReport,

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

    // Stage 4: Library Manager
    lib_tab: LibManagerTab,
    lib_query: String,
    lib_results: Vec<PackageItem>,
    lib_search_rx: Option<mpsc::Receiver<PackageSearchResult>>,
    lib_loading: bool,

    // Stage 5: LSP & Pinout
    lsp_client: Option<LspClient>,
    lsp_status: String,
    lsp_completions: Vec<LspCompletionItem>,
    show_completions: bool,
    pinout_board: PinoutBoard,

    // Stage 6: Remote RPi & Probe-rs
    probe_chip: String,

    // VS Code-style Command Palette & Extensions
    show_command_palette: bool,
    palette_query: String,
    new_plugin_id: String,

    // UI state
    sidebar_tab: SidebarTab,
    bottom_tab: BottomTab,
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

        let initial_devices = DeviceScanner::scan_all();
        let devices = Arc::new(Mutex::new(initial_devices.clone()));

        // Background hardware scanner thread (2s interval)
        let devices_bg = Arc::clone(&devices);
        let ctx_bg = cc.egui_ctx.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(2));
            let scanned = DeviceScanner::scan_all();
            if let Ok(mut guard) = devices_bg.lock() {
                *guard = scanned;
            }
            ctx_bg.request_repaint();
        });

        let toolchains = ToolchainScanner::scan();

        let default_template = &builtin_templates()[0];
        let initial_tab = EditorTab {
            title: default_template.main_file_name.to_string(),
            path: None,
            content: default_template.files[0].1.to_string(),
            language: default_template.language,
            dirty: false,
            highlighted_line: None,
        };

        let (selected_device_idx, selected_board_id, serial_port_override) =
            if let Some(first) = initial_devices.first() {
                let board = first
                    .matched_board_id
                    .clone()
                    .unwrap_or_else(|| "arduino-uno-r3".to_string());
                let port = first
                    .connection
                    .com_port()
                    .unwrap_or_default()
                    .to_string();
                (Some(0), board, port)
            } else {
                (None, "arduino-uno-r3".to_string(), String::new())
            };

        let default_baud = settings.default_baud;
        let status_message = lang
            .tr(
                "FerroIDE готова. Ctrl+Shift+P — палитра команд, Ctrl+Space — автодополнение LSP.",
                "FerroIDE ready. Ctrl+Shift+P for Command Palette, Ctrl+Space for LSP autocomplete.",
            )
            .to_string();

        let mut app = Self {
            settings,
            lang,
            extensions,
            palette,
            active_theme_is_light: active_theme.is_light,
            devices,
            selected_device_idx,
            selected_board_id,
            toolchains,
            project_root: None,
            project_files: Vec::new(),
            tabs: vec![initial_tab],
            active_tab: 0,
            serial: SerialMonitor::new(),
            serial_port_override,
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
            lib_results: Vec::new(),
            lib_search_rx: None,
            lib_loading: false,
            lsp_client: None,
            lsp_status: "LSP: off".to_string(),
            lsp_completions: Vec::new(),
            show_completions: false,
            pinout_board: PinoutBoard::ArduinoUno,
            probe_chip: "RP2040".to_string(),
            show_command_palette: false,
            palette_query: String::new(),
            new_plugin_id: "my-ferro-plugin".to_string(),
            sidebar_tab: SidebarTab::Devices,
            bottom_tab: BottomTab::SerialMonitor,
            board_filter: String::new(),
            status_message,
        };

        app.push_build_log(
            true,
            false,
            format!(
                "FerroIDE v0.3 | Lang: {} | Theme: {} | Plugins: {} | Toolchains: {}/{}",
                app.lang.code().to_uppercase(),
                active_theme.name,
                app.extensions.plugins.iter().filter(|p| p.enabled).count(),
                app.toolchains
                    .tools
                    .iter()
                    .filter(|t| t.is_available())
                    .count(),
                app.toolchains.tools.len(),
            ),
        );

        app
    }

    fn apply_theme(&mut self, ctx: &egui::Context, theme_id: &str) {
        self.settings.active_theme_id = theme_id.to_string();
        let theme = self.extensions.active_theme(theme_id);
        self.palette = UiPalette::from_theme(&theme);
        self.active_theme_is_light = theme.is_light;
        self.palette.apply_to_ctx(ctx, theme.is_light);
        let _ = self.settings.save();
        self.status_message = format!(
            "{}: {}",
            self.lang.tr("Применена тема", "Applied theme"),
            theme.name
        );
    }

    fn set_language_pref(&mut self, pref: LanguagePreference) {
        self.settings.language_pref = pref;
        self.lang = pref.resolve();
        let _ = self.settings.save();
        self.status_message = self
            .lang
            .tr(
                "Язык интерфейса: Русский",
                "Interface language: English",
            )
            .to_string();
    }

    fn reload_extensions(&mut self, ctx: &egui::Context) {
        self.extensions =
            ExtensionRegistry::load(&self.settings, self.project_root.as_deref());
        let tid = self.settings.active_theme_id.clone();
        self.apply_theme(ctx, &tid);
        self.status_message = format!(
            "{} ({})",
            self.lang.tr("Плагины и темы перезагружены", "Plugins & themes reloaded"),
            self.extensions.plugins.len()
        );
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
        self.status_message = format!(
            "{}: {}",
            self.lang.tr("Выбрано устройство", "Selected device"),
            dev.short_label()
        );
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

    fn poll_background_tasks(&mut self) {
        // 1. Feed new Serial Monitor lines to Serial Plotter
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

        // 2. Poll build / flash / package installer task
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
                    if success {
                        self.build_state = BuildState::Succeeded;
                        self.status_message = self
                            .lang
                            .tr("Операция успешно завершена!", "Task completed successfully!")
                            .to_string();
                        self.push_build_log(
                            true,
                            false,
                            format!(
                                "{} (exit {})",
                                self.lang.tr("Успешно завершено", "Completed"),
                                exit_code.unwrap_or(0)
                            ),
                        );
                    } else {
                        self.build_state = BuildState::Failed;
                        self.status_message = self
                            .lang
                            .tr(
                                "Завершено с ошибкой — см. Проблемы / Вывод сборки.",
                                "Failed — see Problems / Build Log.",
                            )
                            .to_string();
                        self.push_build_log(
                            true,
                            true,
                            format!(
                                "{} (exit {:?})",
                                self.lang.tr("Ошибка", "Failed"),
                                exit_code
                            ),
                        );
                    }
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
            // Auto-reconnect Serial Monitor after flashing!
            if let Some((port, baud)) = self.serial_reconnect_after_flash.take() {
                if succeeded && self.settings.auto_reconnect_serial {
                    if self.serial.connect(&port, baud).is_ok() {
                        self.push_build_log(
                            true,
                            false,
                            format!(
                                "{}: {} @ {}",
                                self.lang.tr(
                                    "Serial Monitor автоматически переподключён",
                                    "Serial Monitor auto-reconnected"
                                ),
                                port,
                                baud
                            ),
                        );
                    }
                }
            }
        }

        // 3. Poll Library Search results
        if let Some(rx) = &self.lib_search_rx {
            if let Ok(res) = rx.try_recv() {
                self.lib_loading = false;
                self.lib_search_rx = None;
                match res {
                    PackageSearchResult::Ok(items) => {
                        self.status_message = format!(
                            "{}: {}",
                            self.lang.tr("Найдено библиотек", "Found libraries"),
                            items.len()
                        );
                        self.lib_results = items;
                    }
                    PackageSearchResult::Err(err) => {
                        self.status_message = err;
                    }
                }
            }
        }

        // 4. Poll LSP events
        let lsp_events = self
            .lsp_client
            .as_ref()
            .map(LspClient::poll_events)
            .unwrap_or_default();
        for ev in lsp_events {
            match ev {
                LspEvent::Ready(name) => {
                    self.lsp_status = format!("LSP: {} ✓", name);
                }
                LspEvent::Diagnostics { file, items } => {
                    self.diagnostics.retain(|d| d.file != file);
                    self.diagnostics.extend(items);
                }
                LspEvent::Completions(items) => {
                    self.lsp_completions = items;
                    self.show_completions = !self.lsp_completions.is_empty();
                }
                LspEvent::Log(msg) => {
                    self.push_build_log(true, false, format!("[LSP] {}", msg));
                }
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
        let lang = self.active_language();
        let (wanted_name, tool_kind) = match lang {
            ProjectLanguage::Rust => ("rust-analyzer", ToolKind::RustAnalyzer),
            ProjectLanguage::Cpp => ("clangd", ToolKind::Clangd),
        };

        let already_running = self
            .lsp_client
            .as_ref()
            .is_some_and(|c| c.server_name() == wanted_name);
        if already_running {
            return;
        }

        let Some(exe) = self.toolchains.path_of(tool_kind).map(Path::to_path_buf) else {
            self.lsp_status = format!("LSP: {} (not installed)", wanted_name);
            return;
        };

        match LspClient::start(wanted_name, &exe, &root) {
            Ok(mut client) => {
                if let Some(tab) = self.tabs.get(self.active_tab) {
                    if let Some(p) = &tab.path {
                        let lang_id = match tab.language {
                            ProjectLanguage::Rust => "rust",
                            ProjectLanguage::Cpp => "cpp",
                        };
                        let _ = client.did_open(p, lang_id, &tab.content);
                    }
                }
                self.lsp_status = format!("LSP: {} ...", wanted_name);
                self.lsp_client = Some(client);
            }
            Err(e) => {
                self.lsp_status = format!("LSP err: {}", wanted_name);
                self.push_build_log(true, true, e);
            }
        }
    }

    fn request_lsp_completions(&mut self) {
        self.ensure_lsp_for_active_tab();
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            self.status_message = self
                .lang
                .tr(
                    "Сохраните файл на диск для работы автодополнения LSP.",
                    "Save file to disk to use LSP autocomplete.",
                )
                .to_string();
            return;
        };
        let line = tab.content.lines().count().saturating_sub(1) as u32;
        let col = tab
            .content
            .lines()
            .last()
            .map(|l| l.len() as u32)
            .unwrap_or(0);
        if let Some(client) = &mut self.lsp_client {
            let _ = client.did_change(&path, &tab.content);
            let _ = client.request_completion(&path, line, col);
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
            match std::fs::write(&path, &tab.content) {
                Ok(()) => {
                    tab.title = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| tab.title.clone());
                    tab.language = ProjectLanguage::from_extension(&path);
                    tab.path = Some(path.clone());
                    tab.dirty = false;
                    let content_copy = tab.content.clone();
                    self.status_message = format!(
                        "{}: {}",
                        self.lang.tr("Сохранено", "Saved"),
                        path.display()
                    );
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
                Err(e) => {
                    self.status_message = format!("Save error: {}", e);
                }
            }
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Code & Config",
                &["rs", "ino", "cpp", "c", "h", "hpp", "toml", "json"],
            )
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
        self.settings.last_project_dir = Some(dir);
        let _ = self.settings.save();
        self.reload_project_files();
        self.sidebar_tab = SidebarTab::Files;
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
        if let Some(idx) = self
            .tabs
            .iter()
            .position(|t| t.path.as_deref() == Some(path))
        {
            self.active_tab = idx;
            return;
        }
        match std::fs::read_to_string(path) {
            Ok(content) => {
                let title = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "untitled".to_string());
                let language = ProjectLanguage::from_extension(path);
                let content_clone = content.clone();
                self.tabs.push(EditorTab {
                    title,
                    path: Some(path.to_path_buf()),
                    content,
                    language,
                    dirty: false,
                    highlighted_line: None,
                });
                self.active_tab = self.tabs.len() - 1;
                self.status_message = format!(
                    "{}: {}",
                    self.lang.tr("Открыт файл", "Opened file"),
                    path.display()
                );
                self.ensure_lsp_for_active_tab();
                if let Some(client) = &mut self.lsp_client {
                    let lang_id = match language {
                        ProjectLanguage::Rust => "rust",
                        ProjectLanguage::Cpp => "cpp",
                    };
                    let _ = client.did_open(path, lang_id, &content_clone);
                }
            }
            Err(e) => {
                self.status_message = format!("Open error: {}", e);
            }
        }
    }

    fn jump_to_diagnostic(&mut self, diag: &CompilerDiagnostic) {
        let candidate = PathBuf::from(&diag.file);
        let resolved = if candidate.is_file() {
            Some(candidate)
        } else if let Some(root) = &self.project_root {
            let joined = root.join(&diag.file);
            if joined.is_file() {
                Some(joined)
            } else {
                None
            }
        } else {
            None
        };

        if let Some(path) = resolved {
            self.open_file_in_tab(&path);
        }
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.highlighted_line = Some(diag.line);
        }
        self.status_message = format!(
            "{}: {}:{} — {}",
            self.lang.tr("Переход к строке", "Jump to line"),
            diag.file,
            diag.line,
            diag.message
        );
    }

    fn load_template_in_editor(&mut self, template_id: &str, save_to_disk: bool) {
        if let Some(tpl) = builtin_templates().iter().find(|t| t.id == template_id) {
            self.selected_board_id = tpl.default_board_id.to_string();
            self.sync_pinout_to_board(tpl.default_board_id);

            if save_to_disk {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title(
                        self.lang
                            .tr("Выберите папку для нового проекта", "Select folder for new project"),
                    )
                    .pick_folder()
                {
                    match create_project_from_template(tpl, &dir) {
                        Ok(main_path) => {
                            self.set_project_root(dir);
                            self.open_file_in_tab(&main_path);
                            self.status_message =
                                format!("{} «{}»", self.lang.tr("Создан проект", "Created project"), tpl.name);
                        }
                        Err(e) => self.status_message = format!("Error: {}", e),
                    }
                }
            } else {
                let main_content = tpl
                    .files
                    .iter()
                    .find(|(name, _)| *name == tpl.main_file_name)
                    .map(|(_, content)| *content)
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
            return;
        }

        // Plugin custom templates
        if let Some(custom) = self
            .extensions
            .enabled_custom_templates()
            .into_iter()
            .find(|t| t.id == template_id)
        {
            self.selected_board_id = custom.default_board_id.clone();
            if let Some(main) = custom
                .files
                .iter()
                .find(|f| f.path == custom.main_file_name)
                .or_else(|| custom.files.first())
            {
                self.tabs.push(EditorTab {
                    title: custom.main_file_name,
                    path: None,
                    content: main.content.clone(),
                    language: custom.language,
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
        self.bottom_tab = BottomTab::BuildLog;
        let lang = self.active_language();

        // Auto-release Serial Monitor before flashing & remember to reconnect after!
        if upload {
            if let Some((port, baud)) = self.serial.active_connection() {
                self.serial_reconnect_after_flash = Some((port, baud));
                self.serial.disconnect();
                self.push_build_log(
                    true,
                    false,
                    self.lang
                        .tr(
                            "Serial Monitor временно отключён для прошивки (переподключится автоматически).",
                            "Serial Monitor temporarily paused for flashing (will auto-reconnect).",
                        )
                        .to_string(),
                );
            }
        }

        let project_dir = match lang {
            ProjectLanguage::Cpp => {
                if let Some(path) = self
                    .tabs
                    .get(self.active_tab)
                    .and_then(|t| t.path.clone())
                {
                    path.parent()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| PathBuf::from("."))
                } else {
                    let tmp = std::env::temp_dir().join("ferro_ide_scratch_sketch");
                    let _ = std::fs::create_dir_all(&tmp);
                    let ino = tmp.join("ferro_ide_scratch_sketch.ino");
                    if let Some(tab) = self.tabs.get(self.active_tab) {
                        let _ = std::fs::write(&ino, &tab.content);
                    }
                    tmp
                }
            }
            ProjectLanguage::Rust => {
                if let Some(root) = self.project_root.clone() {
                    root
                } else {
                    self.push_build_log(
                        true,
                        true,
                        self.lang
                            .tr(
                                "Создайте или откройте папку Rust-проекта с Cargo.toml (кнопка «Новый проект»).",
                                "Create or open a Rust project folder with Cargo.toml (New Project button).",
                            )
                            .to_string(),
                    );
                    self.build_state = BuildState::Failed;
                    return;
                }
            }
        };

        let devices = self.current_devices();
        let uf2_drive = self
            .selected_device_idx
            .and_then(|i| devices.get(i))
            .and_then(|d| match &d.connection {
                DeviceConnection::Uf2Drive(p) => Some(p.clone()),
                _ => None,
            })
            .or_else(|| {
                devices.iter().find_map(|d| match &d.connection {
                    DeviceConnection::Uf2Drive(p) => Some(p.clone()),
                    _ => None,
                })
            });

        let custom_board = self
            .extensions
            .enabled_custom_boards()
            .into_iter()
            .find(|b| b.id == self.selected_board_id);

        // Plugin pre/post hooks
        let mut pre_hook = None;
        let mut post_hook = None;
        for p in self.extensions.plugins.iter().filter(|p| p.enabled) {
            if upload {
                if p.manifest.contributes.hooks.pre_flash.is_some() {
                    pre_hook = p.manifest.contributes.hooks.pre_flash.clone();
                }
                if p.manifest.contributes.hooks.post_flash.is_some() {
                    post_hook = p.manifest.contributes.hooks.post_flash.clone();
                }
            } else {
                if p.manifest.contributes.hooks.pre_build.is_some() {
                    pre_hook = p.manifest.contributes.hooks.pre_build.clone();
                }
                if p.manifest.contributes.hooks.post_build.is_some() {
                    post_hook = p.manifest.contributes.hooks.post_build.clone();
                }
            }
        }

        let req = BuildRequest {
            language: lang,
            board_id: self.selected_board_id.clone(),
            custom_fqbn: custom_board.as_ref().and_then(|b| b.arduino_fqbn.clone()),
            custom_rust_target: custom_board.as_ref().and_then(|b| b.rust_target.clone()),
            project_dir,
            port: Some(self.serial_port_override.trim().to_string()),
            uf2_drive,
            upload,
            pre_hook,
            post_hook,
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

        let args = cmd.expand_args(&vars);
        self.bottom_tab = BottomTab::BuildLog;
        self.build_rx = Some(TaskRunner::spawn(
            PathBuf::from(&cmd.program),
            args,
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
        let arduino_cli = self
            .toolchains
            .path_of(ToolKind::ArduinoCli)
            .map(Path::to_path_buf);
        let project_root = self.project_root.clone();

        let (tx, rx) = mpsc::channel();
        self.lib_search_rx = Some(rx);

        thread::spawn(move || {
            let res = match tab {
                LibManagerTab::CppArduino => match arduino_cli {
                    Some(cli) => {
                        let out = if installed_only {
                            list_installed_arduino_libs(&cli)
                        } else {
                            search_arduino_libs(&cli, &query)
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
                        match project_root {
                            Some(root) => PackageSearchResult::Ok(list_project_rust_deps(&root)),
                            None => PackageSearchResult::Err(
                                "Open a Rust project folder with Cargo.toml first".into(),
                            ),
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

    fn ui_top_toolbar(&mut self, ctx: &egui::Context) {
        let devices = self.current_devices();
        let lang = self.lang;
        let accent = self.palette.accent;
        let toolbar_bg = self.palette.bg_toolbar;

        egui::TopBottomPanel::top("top_toolbar")
            .frame(
                egui::Frame::NONE
                    .fill(toolbar_bg)
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("FerroIDE").strong().size(16.0).color(accent));

                    let code_lang = self.active_language();
                    let lang_color = match code_lang {
                        ProjectLanguage::Rust => Color32::from_rgb(235, 115, 58),
                        ProjectLanguage::Cpp => Color32::from_rgb(76, 158, 240),
                    };
                    ui.label(
                        RichText::new(format!("[{}]", code_lang.label()))
                            .strong()
                            .color(lang_color),
                    );

                    ui.separator();

                    let busy = self.build_rx.is_some();
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(lang.tr("✓ Проверить", "✓ Verify")),
                        )
                        .clicked()
                    {
                        self.trigger_verify_or_upload(false);
                    }

                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(
                                RichText::new(lang.tr("⚡ Прошить", "⚡ Upload"))
                                    .color(accent)
                                    .strong(),
                            ),
                        )
                        .clicked()
                    {
                        self.trigger_verify_or_upload(true);
                    }

                    ui.separator();

                    // Board selector (Built-in + Plugin Custom Boards)
                    let custom_boards = self.extensions.enabled_custom_boards();
                    let current_board_name = find_board_by_id(&self.selected_board_id)
                        .map(|b| b.name.to_string())
                        .or_else(|| {
                            custom_boards
                                .iter()
                                .find(|b| b.id == self.selected_board_id)
                                .map(|b| b.name.clone())
                        })
                        .unwrap_or_else(|| lang.tr("Выберите плату", "Select board").to_string());

                    egui::ComboBox::from_id_salt("board_selector")
                        .width(210.0)
                        .selected_text(current_board_name)
                        .show_ui(ui, |ui| {
                            let families = [
                                BoardFamily::ArduinoAvr,
                                BoardFamily::ArduinoArm,
                                BoardFamily::RaspberryPiMcu,
                                BoardFamily::RaspberryPiSbc,
                                BoardFamily::Espressif,
                                BoardFamily::Stm32,
                            ];
                            for fam in families {
                                ui.label(
                                    RichText::new(fam.to_string())
                                        .strong()
                                        .size(11.5)
                                        .color(self.palette.text_muted),
                                );
                                for board in board_catalog().iter().filter(|b| b.family == fam) {
                                    if ui
                                        .selectable_value(
                                            &mut self.selected_board_id,
                                            board.id.to_string(),
                                            format!("{} ({})", board.name, board.mcu),
                                        )
                                        .clicked()
                                    {
                                        self.serial_baud = board.default_baud;
                                        self.sync_pinout_to_board(board.id);
                                    }
                                }
                                ui.separator();
                            }
                            if !custom_boards.is_empty() {
                                ui.label(
                                    RichText::new(lang.tr("Платы из плагинов", "Plugin Boards"))
                                        .strong()
                                        .color(accent),
                                );
                                for cb in &custom_boards {
                                    if ui
                                        .selectable_value(
                                            &mut self.selected_board_id,
                                            cb.id.clone(),
                                            format!("{} ({})", cb.name, cb.mcu),
                                        )
                                        .clicked()
                                    {
                                        self.serial_baud = cb.default_baud;
                                    }
                                }
                            }
                        });

                    // Device / COM port selector
                    let selected_dev_label = self
                        .selected_device_idx
                        .and_then(|i| devices.get(i))
                        .map(DetectedDevice::short_label)
                        .unwrap_or_else(|| {
                            if devices.is_empty() {
                                lang.tr("Нет плат USB", "No USB boards").to_string()
                            } else {
                                lang.tr("Выберите COM / UF2", "Select COM / UF2").to_string()
                            }
                        });

                    egui::ComboBox::from_id_salt("device_selector")
                        .width(210.0)
                        .selected_text(selected_dev_label)
                        .show_ui(ui, |ui| {
                            if devices.is_empty() {
                                ui.label(lang.tr("Платы не обнаружены", "No devices detected"));
                            } else {
                                for (idx, dev) in devices.iter().enumerate() {
                                    let selected = self.selected_device_idx == Some(idx);
                                    if ui.selectable_label(selected, dev.short_label()).clicked() {
                                        self.select_device(idx, dev);
                                    }
                                }
                            }
                        });

                    if ui
                        .button("🔄")
                        .on_hover_text(lang.tr("Сканировать COM/UF2", "Scan COM/UF2"))
                        .clicked()
                    {
                        self.refresh_devices_now();
                    }

                    ui.separator();

                    // Project menu
                    ui.menu_button(lang.tr("📄 Проект", "📄 Project"), |ui| {
                        ui.label(
                            RichText::new(lang.tr("Открыть шаблон в редакторе:", "Open template in tab:"))
                                .small(),
                        );
                        for tpl in builtin_templates() {
                            if ui.button(tpl.name).clicked() {
                                self.load_template_in_editor(tpl.id, false);
                                ui.close_menu();
                            }
                        }
                        for ct in self.extensions.enabled_custom_templates() {
                            if ui.button(format!("[Plugin] {}", ct.name)).clicked() {
                                self.load_template_in_editor(&ct.id, false);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label(
                            RichText::new(lang.tr("Создать папку проекта на диске:", "Scaffold project folder:"))
                                .small(),
                        );
                        for tpl in builtin_templates() {
                            if ui.button(format!("📁 {}", tpl.name)).clicked() {
                                self.load_template_in_editor(tpl.id, true);
                                ui.close_menu();
                            }
                        }
                    });

                    if ui.button(lang.tr("📂 Папка", "📂 Open")).clicked() {
                        self.open_folder_dialog();
                    }
                    if ui.button(lang.tr("📄 Файл", "📄 File")).clicked() {
                        self.open_file_dialog();
                    }
                    if ui.button(lang.tr("💾 Сохранить", "💾 Save")).clicked() {
                        self.save_active_tab();
                    }

                    ui.separator();

                    // Command Palette button (VS Code style)
                    if ui
                        .button("⌘")
                        .on_hover_text(lang.tr(
                            "Палитра команд (Ctrl+Shift+P)",
                            "Command Palette (Ctrl+Shift+P)",
                        ))
                        .clicked()
                    {
                        self.show_command_palette = !self.show_command_palette;
                        self.palette_query.clear();
                    }

                    // Quick Language toggle (Auto / RU / EN)
                    egui::ComboBox::from_id_salt("lang_selector")
                        .width(82.0)
                        .selected_text(match self.settings.language_pref {
                            LanguagePreference::Auto => {
                                format!("🌐 {}", self.lang.code().to_uppercase())
                            }
                            LanguagePreference::Ru => "🇷🇺 RU".to_string(),
                            LanguagePreference::En => "🇺🇸 EN".to_string(),
                        })
                        .show_ui(ui, |ui| {
                            for pref in [
                                LanguagePreference::Auto,
                                LanguagePreference::Ru,
                                LanguagePreference::En,
                            ] {
                                if ui
                                    .selectable_label(
                                        self.settings.language_pref == pref,
                                        pref.label(self.lang),
                                    )
                                    .clicked()
                                {
                                    self.set_language_pref(pref);
                                }
                            }
                        });
                });
            });
    }

    fn ui_left_sidebar(&mut self, ctx: &egui::Context) {
        let devices = self.current_devices();
        let lang = self.lang;

        egui::SidePanel::left("left_sidebar")
            .resizable(true)
            .default_width(310.0)
            .min_width(225.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(
                        &mut self.sidebar_tab,
                        SidebarTab::Devices,
                        format!("🔌 {} ({})", lang.tr("Платы", "Boards"), devices.len()),
                    );
                    ui.selectable_value(
                        &mut self.sidebar_tab,
                        SidebarTab::Files,
                        lang.tr("📁 Файлы", "📁 Files"),
                    );
                    ui.selectable_value(
                        &mut self.sidebar_tab,
                        SidebarTab::Libraries,
                        lang.tr("📦 Либы", "📦 Libs"),
                    );
                    ui.selectable_value(
                        &mut self.sidebar_tab,
                        SidebarTab::Toolchains,
                        lang.tr("🔧 Тулчейны", "🔧 Tools"),
                    );
                    ui.selectable_value(
                        &mut self.sidebar_tab,
                        SidebarTab::Extensions,
                        lang.tr("🧩 Плагины", "🧩 Plugins"),
                    );
                    ui.selectable_value(
                        &mut self.sidebar_tab,
                        SidebarTab::RemoteDebug,
                        "🍓 RPi / Debug",
                    );
                });
                ui.separator();

                match self.sidebar_tab {
                    SidebarTab::Devices => self.ui_devices_panel(ui, &devices),
                    SidebarTab::Files => self.ui_files_panel(ui),
                    SidebarTab::Libraries => self.ui_libraries_panel(ui),
                    SidebarTab::Toolchains => self.ui_toolchains_panel(ui),
                    SidebarTab::Extensions => self.ui_extensions_panel(ctx, ui),
                    SidebarTab::RemoteDebug => self.ui_remote_debug_panel(ui),
                }
            });
    }

    fn ui_devices_panel(&mut self, ui: &mut Ui, devices: &[DetectedDevice]) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang.tr("Автопоиск каждые 2 сек", "Auto-scan every 2s"))
                    .small()
                    .weak(),
            );
            if ui.small_button(lang.tr("Сканировать", "Scan")).clicked() {
                self.refresh_devices_now();
            }
        });
        ui.add_space(4.0);

        ScrollArea::vertical().show(ui, |ui| {
            if devices.is_empty() {
                ui.group(|ui| {
                    ui.label(
                        RichText::new(lang.tr(
                            "Подключённые платы не обнаружены",
                            "No connected boards detected",
                        ))
                        .strong()
                        .color(Color32::from_rgb(230, 180, 110)),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(lang.tr(
                            "• Подключите Arduino (Uno/Nano/Mega/R4) по USB — COM-порт появится автоматически.\n\
                             • Для Raspberry Pi Pico / Pico 2 зажмите BOOTSEL при подключении USB — определится UF2-диск.",
                            "• Plug Arduino (Uno/Nano/Mega/R4) via USB — COM port appears automatically.\n\
                             • For Raspberry Pi Pico / Pico 2 hold BOOTSEL while plugging USB — UF2 drive is detected automatically.",
                        ))
                        .small()
                        .weak(),
                    );
                });
                return;
            }

            for (idx, dev) in devices.iter().enumerate() {
                let is_selected = self.selected_device_idx == Some(idx);
                let stroke_color = if is_selected {
                    self.palette.accent
                } else {
                    self.palette.border
                };

                egui::Frame::NONE
                    .fill(self.palette.bg_card)
                    .stroke(egui::Stroke::new(1.0_f32, stroke_color))
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (badge, color) = match dev.confidence {
                                DeviceConfidence::Exact => {
                                    ("EXACT", Color32::from_rgb(100, 210, 130))
                                }
                                DeviceConfidence::UsbBridgeClone => {
                                    ("CLONE", Color32::from_rgb(240, 190, 90))
                                }
                                DeviceConfidence::UnknownSerial => {
                                    ("PORT", Color32::from_rgb(150, 160, 175))
                                }
                            };
                            ui.label(RichText::new(format!("[{}]", badge)).strong().color(color));
                            ui.label(RichText::new(dev.connection.display_label()).strong());
                        });

                        ui.label(RichText::new(&dev.display_name).size(13.0));
                        if let Some(vp) = dev.vid_pid_hex() {
                            ui.label(RichText::new(format!("USB VID:PID {}", vp)).small().weak());
                        }
                        if let Some(m) = &dev.manufacturer {
                            ui.label(RichText::new(m).small().weak());
                        }

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.small_button(lang.tr("Выбрать", "Select")).clicked() {
                                self.select_device(idx, dev);
                            }
                            if let DeviceConnection::SerialPort(port) = &dev.connection {
                                if ui.small_button("Serial").clicked() {
                                    self.select_device(idx, dev);
                                    self.bottom_tab = BottomTab::SerialMonitor;
                                    if let Err(e) = self.serial.connect(port, self.serial_baud) {
                                        self.status_message = e.to_string();
                                    }
                                }
                            }
                        });
                    });
                ui.add_space(6.0);
            }
        });
    }

    fn ui_files_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        if let Some(root) = self.project_root.clone() {
            ui.label(RichText::new(root.display().to_string()).small().strong());
            if ui.small_button(lang.tr("Обновить", "Refresh")).clicked() {
                self.reload_project_files();
            }
            ui.separator();

            let files = self.project_files.clone();
            ScrollArea::vertical().show(ui, |ui| {
                for file in &files {
                    let rel = file
                        .strip_prefix(&root)
                        .unwrap_or(file)
                        .display()
                        .to_string();
                    if ui.selectable_label(false, rel).clicked() {
                        self.open_file_in_tab(file);
                    }
                }
            });
        } else {
            ui.label(lang.tr("Папка проекта не открыта.", "No project folder open."));
            ui.add_space(6.0);
            if ui
                .button(lang.tr("📂 Открыть папку проекта", "📂 Open Project Folder"))
                .clicked()
            {
                self.open_folder_dialog();
            }
            ui.separator();
            ui.label(RichText::new(lang.tr("Быстрые шаблоны:", "Quick Templates:")).strong());
            for tpl in builtin_templates() {
                if ui.button(tpl.name).clicked() {
                    self.load_template_in_editor(tpl.id, false);
                }
            }
        }
    }

    fn ui_libraries_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.lib_tab, LibManagerTab::CppArduino, "C++ (Arduino)");
            ui.selectable_value(&mut self.lib_tab, LibManagerTab::RustCrates, "Rust (crates.io)");
        });
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let hint = match self.lib_tab {
                LibManagerTab::CppArduino => "Servo, Wire, NeoPixel, BME280...",
                LibManagerTab::RustCrates => "embedded-hal, embassy-rp, ssd1306...",
            };
            let resp = ui.add(
                TextEdit::singleline(&mut self.lib_query)
                    .desired_width(165.0)
                    .hint_text(hint),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(lang.tr("Поиск", "Search")).clicked() || enter) && !self.lib_loading {
                self.start_library_search(false);
            }
        });

        ui.horizontal(|ui| {
            if ui
                .small_button(lang.tr("📋 Установленные", "📋 Installed"))
                .clicked()
                && !self.lib_loading
            {
                self.start_library_search(true);
            }
            if self.lib_loading {
                ui.spinner();
            }
        });
        ui.separator();

        let results = self.lib_results.clone();
        ScrollArea::vertical().show(ui, |ui| {
            if results.is_empty() {
                ui.label(
                    RichText::new(lang.tr(
                        "Введите название библиотеки и нажмите «Поиск» или «Установленные».",
                        "Type a library/crate name and click Search or Installed.",
                    ))
                    .small()
                    .weak(),
                );
                return;
            }

            for item in &results {
                egui::Frame::NONE
                    .fill(self.palette.bg_card)
                    .stroke(egui::Stroke::new(1.0_f32, self.palette.border))
                    .corner_radius(5.0)
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&item.name).strong());
                            ui.label(RichText::new(&item.version).small().weak());
                        });
                        if !item.description.is_empty() {
                            ui.label(RichText::new(&item.description).small().weak());
                        }
                        ui.add_space(3.0);
                        ui.horizontal(|ui| {
                            let busy = self.build_rx.is_some();
                            if item.installed {
                                if ui
                                    .add_enabled(
                                        !busy,
                                        egui::Button::new(lang.tr("Удалить", "Remove")).small(),
                                    )
                                    .clicked()
                                {
                                    self.install_or_remove_package(item, true);
                                }
                            } else if ui
                                .add_enabled(
                                    !busy,
                                    egui::Button::new(lang.tr("⬇ Установить", "⬇ Install")).small(),
                                )
                                .clicked()
                            {
                                self.install_or_remove_package(item, false);
                            }
                        });
                    });
                ui.add_space(4.0);
            }
        });
    }

    fn install_or_remove_package(&mut self, item: &PackageItem, remove: bool) {
        self.bottom_tab = BottomTab::BuildLog;
        match self.lib_tab {
            LibManagerTab::CppArduino => {
                if let Some(cli) = self
                    .toolchains
                    .path_of(ToolKind::ArduinoCli)
                    .map(Path::to_path_buf)
                {
                    self.build_rx =
                        Some(spawn_install_arduino_lib(cli, item.name.clone(), remove));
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
                } else {
                    self.push_build_log(
                        true,
                        true,
                        self.lang
                            .tr(
                                "Откройте папку Rust-проекта с Cargo.toml для добавления крейта.",
                                "Open a Rust project folder with Cargo.toml to add crates.",
                            )
                            .to_string(),
                    );
                }
            }
        }
    }

    fn ui_toolchains_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        if ui
            .small_button(lang.tr("🔄 Перепроверить", "🔄 Re-scan"))
            .clicked()
        {
            self.toolchains = ToolchainScanner::scan();
        }
        ui.separator();

        let busy = self.build_rx.is_some();
        ScrollArea::vertical().show(ui, |ui| {
            for tool in &self.toolchains.tools {
                ui.horizontal(|ui| {
                    if tool.is_available() {
                        ui.label(RichText::new("●").color(Color32::from_rgb(90, 210, 120)));
                    } else {
                        ui.label(RichText::new("○").color(Color32::from_rgb(220, 110, 100)));
                    }
                    ui.label(RichText::new(tool.kind.executable_name()).strong());

                    if !tool.is_available() {
                        let install_action = match tool.kind {
                            ToolKind::ProbeRs => Some(ToolchainInstallAction::CargoCrate("probe-rs-tools")),
                            ToolKind::Elf2Uf2 => Some(ToolchainInstallAction::CargoCrate("elf2uf2-rs")),
                            ToolKind::Ravedude => Some(ToolchainInstallAction::CargoCrate("ravedude")),
                            ToolKind::Espflash => Some(ToolchainInstallAction::CargoCrate("espflash")),
                            ToolKind::RustAnalyzer => Some(ToolchainInstallAction::RustComponent("rust-analyzer")),
                            _ => None,
                        };
                        if let Some(act) = install_action {
                            if ui
                                .add_enabled(!busy, egui::Button::new("⬇").small())
                                .on_hover_text(lang.tr("Установить в 1 клик", "1-click install"))
                                .clicked()
                            {
                                self.bottom_tab = BottomTab::BuildLog;
                                self.build_rx =
                                    Some(spawn_toolchain_install(self.toolchains.clone(), act));
                            }
                        }
                    }
                });
                if let Some(ver) = &tool.version {
                    ui.label(RichText::new(ver).small().weak());
                } else {
                    ui.label(RichText::new(tool.kind.install_hint()).small().weak());
                }
                ui.add_space(3.0);
            }

            ui.separator();
            ui.label(RichText::new(lang.tr("Быстрая установка Rust targets:", "1-Click Rust Targets:")).strong());
            for (target, label) in [
                ("thumbv6m-none-eabi", "RP2040 / Pico / SAMD21"),
                ("thumbv8m.main-none-eabihf", "RP2350 / Pico 2"),
                ("thumbv7em-none-eabihf", "STM32F4 / Uno R4 / nRF52"),
                ("riscv32imc-unknown-none-elf", "ESP32-C3 (RISC-V)"),
                ("aarch64-unknown-linux-gnu", "Raspberry Pi 3/4/5 Linux"),
            ] {
                let installed = self.toolchains.has_rust_target(target);
                ui.horizontal(|ui| {
                    ui.label(if installed { "✓" } else { "○" });
                    ui.label(RichText::new(label).small());
                    if !installed
                        && ui
                            .add_enabled(!busy, egui::Button::new("+").small())
                            .on_hover_text(format!("rustup target add {}", target))
                            .clicked()
                    {
                        self.bottom_tab = BottomTab::BuildLog;
                        self.build_rx = Some(spawn_toolchain_install(
                            self.toolchains.clone(),
                            ToolchainInstallAction::RustTarget(target),
                        ));
                    }
                });
            }

            ui.separator();
            ui.label(RichText::new(lang.tr("Ядра плат Arduino C++:", "Arduino C++ Cores:")).strong());
            for (core_id, label, url) in [
                ("arduino:avr", "Arduino AVR (Uno/Nano/Mega)", None),
                (
                    "rp2040:rp2040",
                    "Raspberry Pi Pico / Pico 2",
                    Some("https://github.com/earlephilhower/arduino-pico/releases/download/global/package_rp2040_index.json"),
                ),
                (
                    "esp32:esp32",
                    "ESP32 / S3 / C3",
                    Some("https://espressif.github.io/arduino-esp32/package_esp32_index.json"),
                ),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).small());
                    if ui
                        .add_enabled(!busy, egui::Button::new("⬇").small())
                        .on_hover_text(format!("arduino-cli core install {}", core_id))
                        .clicked()
                    {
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
            }
        });
    }

    fn ui_extensions_panel(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        let lang = self.lang;

        // Theme & Settings Section
        ui.label(RichText::new(lang.tr("🎨 Темы и Настройки", "🎨 Themes & Settings")).strong());
        let themes = self.extensions.themes.clone();
        let active_name = themes
            .iter()
            .find(|t| t.id == self.settings.active_theme_id)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| self.settings.active_theme_id.clone());

        let mut picked_theme: Option<String> = None;
        egui::ComboBox::from_id_salt("theme_selector")
            .width(220.0)
            .selected_text(active_name)
            .show_ui(ui, |ui| {
                for theme in &themes {
                    if ui
                        .selectable_label(self.settings.active_theme_id == theme.id, &theme.name)
                        .clicked()
                    {
                        picked_theme = Some(theme.id.clone());
                    }
                }
            });
        if let Some(tid) = picked_theme {
            self.apply_theme(ctx, &tid);
        }

        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(lang.tr("➕ Импорт темы (.json)", "➕ Import Theme (.json)"))
                .clicked()
            {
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
            if ui
                .small_button(lang.tr("🔄 Перезагрузить", "🔄 Reload"))
                .clicked()
            {
                self.reload_extensions(ctx);
            }
        });

        if ui
            .checkbox(
                &mut self.settings.auto_reconnect_serial,
                lang.tr("Авто-возврат Serial после прошивки", "Auto-reconnect Serial after flash"),
            )
            .changed()
        {
            let _ = self.settings.save();
        }
        if ui
            .checkbox(
                &mut self.settings.lsp_enabled,
                lang.tr("Включить LSP (rust-analyzer / clangd)", "Enable LSP (rust-analyzer / clangd)"),
            )
            .changed()
        {
            let _ = self.settings.save();
            if !self.settings.lsp_enabled {
                self.lsp_client = None;
                self.lsp_status = "LSP: off".into();
            }
        }

        ui.separator();
        ui.label(
            RichText::new(lang.tr(
                "🧩 Плагины (VS Code-style)",
                "🧩 Plugins (VS Code-style)",
            ))
            .strong(),
        );

        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(lang.tr("📦 Установить .json", "📦 Install .json"))
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("FerroIDE Plugin Manifest", &["json"])
                    .pick_file()
                {
                    match ExtensionRegistry::install_plugin_file(&path) {
                        Ok(m) => {
                            self.reload_extensions(ctx);
                            self.status_message = format!("Installed plugin: {}", m.name);
                        }
                        Err(e) => self.status_message = e,
                    }
                }
            }
        });

        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.new_plugin_id)
                    .desired_width(135.0)
                    .hint_text("my-plugin"),
            );
            if ui
                .small_button(lang.tr("✨ Создать свой", "✨ Scaffold"))
                .on_hover_text(lang.tr(
                    "Создать заготовку плагина ferro-plugin.json и открыть её в редакторе",
                    "Create a sample ferro-plugin.json and open it in the editor",
                ))
                .clicked()
            {
                let id = self.new_plugin_id.trim().to_string();
                if !id.is_empty() {
                    match ExtensionRegistry::scaffold_sample_plugin(&id) {
                        Ok(path) => {
                            self.reload_extensions(ctx);
                            self.open_file_in_tab(&path);
                        }
                        Err(e) => self.status_message = e,
                    }
                }
            }
        });

        ui.label(
            RichText::new(format!(
                "{}: {}",
                lang.tr("Папка плагинов", "Plugins dir"),
                AppSettings::user_plugins_dir().display()
            ))
            .small()
            .weak(),
        );
        ui.add_space(4.0);

        let mut toggle_action: Option<(String, bool)> = None;
        let mut open_manifest: Option<PathBuf> = None;

        ScrollArea::vertical().show(ui, |ui| {
            for plugin in &self.extensions.plugins {
                let m = &plugin.manifest;
                egui::Frame::NONE
                    .fill(self.palette.bg_card)
                    .stroke(egui::Stroke::new(1.0_f32, self.palette.border))
                    .corner_radius(5.0)
                    .inner_margin(7.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut enabled = plugin.enabled;
                            if ui.checkbox(&mut enabled, "").changed() {
                                toggle_action = Some((m.id.clone(), enabled));
                            }
                            ui.label(RichText::new(&m.name).strong());
                            ui.label(RichText::new(format!("v{}", m.version)).small().weak());
                        });
                        ui.label(RichText::new(&m.description).small().weak());

                        let c = &m.contributes;
                        let summary = format!(
                            "themes:{} boards:{} cmds:{} snippets:{}",
                            c.themes.len(),
                            c.boards.len(),
                            c.commands.len(),
                            c.snippets.len()
                        );
                        ui.label(RichText::new(summary).small().color(self.palette.accent));

                        if let Some(src) = &plugin.source_path {
                            if ui.small_button(lang.tr("Редактировать JSON", "Edit JSON")).clicked()
                            {
                                open_manifest = Some(src.clone());
                            }
                        }
                    });
                ui.add_space(4.0);
            }
        });

        if let Some((pid, en)) = toggle_action {
            self.settings.set_plugin_enabled(&pid, en);
            let _ = self.settings.save();
            self.reload_extensions(ctx);
        }
        if let Some(p) = open_manifest {
            self.open_file_in_tab(&p);
        }
    }

    fn ui_remote_debug_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let busy = self.build_rx.is_some();

        ScrollArea::vertical().show(ui, |ui| {
            ui.label(
                RichText::new(lang.tr(
                    "🍓 Raspberry Pi Linux SBC (SSH / SCP)",
                    "🍓 Raspberry Pi Linux SBC (SSH / SCP)",
                ))
                .strong(),
            );

            if self.settings.ssh_profiles.is_empty() {
                self.settings.ssh_profiles.push(Default::default());
            }
            let idx = self
                .settings
                .active_ssh_profile
                .min(self.settings.ssh_profiles.len() - 1);
            let mut changed = false;

            {
                let prof = &mut self.settings.ssh_profiles[idx];
                ui.label(RichText::new("Host / IP:").small());
                changed |= ui.text_edit_singleline(&mut prof.host).changed();
                ui.label(RichText::new("User:").small());
                changed |= ui.text_edit_singleline(&mut prof.username).changed();
                ui.label(RichText::new(lang.tr("Удалённая папка:", "Remote dir:")).small());
                changed |= ui.text_edit_singleline(&mut prof.remote_dir).changed();
                let mut key_str = prof.identity_file.clone().unwrap_or_default();
                ui.label(RichText::new("SSH Key (optional):").small());
                if ui.text_edit_singleline(&mut key_str).changed() {
                    prof.identity_file = if key_str.trim().is_empty() {
                        None
                    } else {
                        Some(key_str)
                    };
                    changed = true;
                }
                changed |= ui
                    .checkbox(
                        &mut prof.run_after_upload,
                        lang.tr("Собрать и запустить на RPi", "Build & run on RPi"),
                    )
                    .changed();
            }
            if changed {
                let _ = self.settings.save();
            }

            if ui
                .add_enabled(
                    !busy,
                    egui::Button::new(lang.tr("🚀 Деплой на Raspberry Pi", "🚀 Deploy to Raspberry Pi")),
                )
                .clicked()
            {
                if let Some(root) = self.project_root.clone() {
                    let prof = self.settings.ssh_profiles[idx].clone();
                    let code_lang = self.active_language();
                    self.bottom_tab = BottomTab::BuildLog;
                    self.build_rx = Some(spawn_rpi_ssh_deploy(prof, root, code_lang));
                } else {
                    self.status_message = lang
                        .tr(
                            "Откройте папку проекта перед SSH-деплоем.",
                            "Open a project folder before SSH deploy.",
                        )
                        .to_string();
                }
            }

            ui.separator();
            ui.label(
                RichText::new(lang.tr(
                    "🪲 SWD Отладчик / probe-rs RTT",
                    "🪲 SWD Debug / probe-rs RTT",
                ))
                .strong(),
            );
            ui.horizontal(|ui| {
                ui.label("Chip:");
                ui.add(TextEdit::singleline(&mut self.probe_chip).desired_width(120.0));
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("⚡ Flash + RTT"))
                    .clicked()
                {
                    let root = self
                        .project_root
                        .clone()
                        .unwrap_or_else(|| PathBuf::from("."));
                    self.bottom_tab = BottomTab::BuildLog;
                    self.build_rx = Some(spawn_probe_rs_rtt(
                        self.toolchains.clone(),
                        root,
                        self.probe_chip.clone(),
                        false,
                    ));
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("📡 Attach RTT"))
                    .clicked()
                {
                    let root = self
                        .project_root
                        .clone()
                        .unwrap_or_else(|| PathBuf::from("."));
                    self.bottom_tab = BottomTab::BuildLog;
                    self.build_rx = Some(spawn_probe_rs_rtt(
                        self.toolchains.clone(),
                        root,
                        self.probe_chip.clone(),
                        true,
                    ));
                }
            });
        });
    }

    fn ui_bottom_panel(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        egui::TopBottomPanel::bottom("bottom_panel")
            .resizable(true)
            .default_height(250.0)
            .min_height(150.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let serial_label = if self.serial.is_connected() {
                        "📟 Serial (ON)"
                    } else {
                        "📟 Serial"
                    };
                    ui.selectable_value(
                        &mut self.bottom_tab,
                        BottomTab::SerialMonitor,
                        serial_label,
                    );
                    ui.selectable_value(
                        &mut self.bottom_tab,
                        BottomTab::SerialPlotter,
                        lang.tr("📈 Плоттер", "📈 Plotter"),
                    );
                    ui.selectable_value(
                        &mut self.bottom_tab,
                        BottomTab::Problems,
                        format!(
                            "⚠ {} ({})",
                            lang.tr("Проблемы", "Problems"),
                            self.diagnostics.len()
                        ),
                    );
                    let build_label = match self.build_state {
                        BuildState::Idle => lang.tr("🔨 Вывод", "🔨 Output"),
                        BuildState::Running => lang.tr("🔨 Сборка... ⏳", "🔨 Running... ⏳"),
                        BuildState::Succeeded => lang.tr("🔨 Вывод ✓", "🔨 Output ✓"),
                        BuildState::Failed => lang.tr("🔨 Вывод ✗", "🔨 Output ✗"),
                    };
                    ui.selectable_value(&mut self.bottom_tab, BottomTab::BuildLog, build_label);
                    ui.selectable_value(
                        &mut self.bottom_tab,
                        BottomTab::Pinout,
                        lang.tr("📌 Распиновка", "📌 Pinout"),
                    );
                    ui.selectable_value(
                        &mut self.bottom_tab,
                        BottomTab::BoardsCatalog,
                        format!(
                            "📋 {} ({})",
                            lang.tr("Платы", "Boards"),
                            board_catalog().len() + self.extensions.enabled_custom_boards().len()
                        ),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(&self.status_message).small().weak());
                    });
                });
                ui.separator();

                match self.bottom_tab {
                    BottomTab::SerialMonitor => self.ui_serial_monitor(ui),
                    BottomTab::SerialPlotter => show_serial_plotter(
                        ui,
                        &mut self.plotter,
                        self.lang,
                        &self.palette,
                        &mut self.plotter_demo_phase,
                    ),
                    BottomTab::Problems => self.ui_problems_panel(ui),
                    BottomTab::BuildLog => self.ui_build_log(ui),
                    BottomTab::Pinout => {
                        show_pinout_viewer(ui, &mut self.pinout_board, self.lang, &self.palette)
                    }
                    BottomTab::BoardsCatalog => self.ui_boards_catalog(ui),
                }
            });
    }

    fn ui_serial_monitor(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        ui.horizontal_wrapped(|ui| {
            ui.label(lang.tr("Порт:", "Port:"));
            ui.add(
                TextEdit::singleline(&mut self.serial_port_override)
                    .desired_width(92.0)
                    .hint_text("COM3"),
            );

            ui.label(lang.tr("Бод:", "Baud:"));
            egui::ComboBox::from_id_salt("baud_combo")
                .width(86.0)
                .selected_text(self.serial_baud.to_string())
                .show_ui(ui, |ui| {
                    for &rate in STANDARD_BAUD_RATES {
                        ui.selectable_value(&mut self.serial_baud, rate, rate.to_string());
                    }
                });

            if self.serial.is_connected() {
                if ui
                    .button(
                        RichText::new(lang.tr("■ Отключить", "■ Disconnect"))
                            .color(Color32::from_rgb(245, 120, 120)),
                    )
                    .clicked()
                {
                    self.serial.disconnect();
                }
                if ui.button("↺ DTR Reset").clicked() {
                    if let Err(e) = self.serial.pulse_dtr_reset() {
                        self.status_message = e.to_string();
                    }
                }
            } else if ui
                .button(
                    RichText::new(lang.tr("▶ Подключить", "▶ Connect"))
                        .color(Color32::from_rgb(110, 225, 140)),
                )
                .clicked()
            {
                let port = self.serial_port_override.trim().to_string();
                if port.is_empty() {
                    self.status_message = lang
                        .tr("Укажите COM-порт.", "Specify a COM port.")
                        .to_string();
                } else if let Err(e) = self.serial.connect(&port, self.serial_baud) {
                    self.status_message = e.to_string();
                }
            }

            if ui.button(lang.tr("Очистить", "Clear")).clicked() {
                self.serial.clear();
                self.serial_ingested_count = 0;
            }
            ui.checkbox(&mut self.serial_autoscroll, lang.tr("Автоскролл", "Auto-scroll"));
            ui.checkbox(&mut self.serial_timestamps, lang.tr("Время", "Timestamps"));

            ui.label(
                RichText::new(format!(
                    "RX: {} B | TX: {} B",
                    self.serial.rx_bytes(),
                    self.serial.tx_bytes()
                ))
                .small()
                .weak(),
            );
        });

        ui.add_space(4.0);
        let send_height = 28.0;
        let log_height = (ui.available_height() - send_height - 8.0).max(50.0);

        let entries = self.serial.snapshot_logs();
        ScrollArea::vertical()
            .id_salt("serial_log_scroll")
            .max_height(log_height)
            .stick_to_bottom(self.serial_autoscroll)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                for entry in &entries {
                    let (prefix, color) = match entry.direction {
                        SerialDirection::Rx => ("< ", self.palette.text_primary),
                        SerialDirection::Tx => ("> ", Color32::from_rgb(115, 220, 145)),
                        SerialDirection::System => ("* ", self.palette.text_muted),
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

        ui.horizontal(|ui| {
            let resp = ui.add(
                TextEdit::singleline(&mut self.serial_input)
                    .desired_width((ui.available_width() - 220.0).max(160.0))
                    .hint_text(lang.tr("Отправить на устройство...", "Send to device...")),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            egui::ComboBox::from_id_salt("line_ending_combo")
                .width(105.0)
                .selected_text(self.serial_ending.label())
                .show_ui(ui, |ui| {
                    for &ending in LineEnding::all() {
                        ui.selectable_value(&mut self.serial_ending, ending, ending.label());
                    }
                });

            if (ui.button(lang.tr("Отправить", "Send")).clicked() || enter)
                && !self.serial_input.is_empty()
            {
                let msg = std::mem::take(&mut self.serial_input);
                if let Err(e) = self.serial.send_text(&msg, self.serial_ending) {
                    self.status_message = e.to_string();
                }
                resp.request_focus();
            }
        });
    }

    fn ui_problems_panel(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let diags = self.diagnostics.clone();
        if diags.is_empty() {
            ui.label(
                RichText::new(lang.tr(
                    "Ошибок и предупреждений нет. Запустите «Проверить» или включите LSP.",
                    "No errors or warnings. Click Verify or enable LSP.",
                ))
                .weak(),
            );
            return;
        }
        ScrollArea::vertical().show(ui, |ui| {
            for diag in &diags {
                let (icon, color) = match diag.severity {
                    DiagnosticSeverity::Error => ("✖", Color32::from_rgb(245, 110, 110)),
                    DiagnosticSeverity::Warning => ("▲", Color32::from_rgb(240, 195, 95)),
                    DiagnosticSeverity::Info => ("ℹ", Color32::from_rgb(110, 185, 245)),
                };
                let text = format!(
                    "{} {}:{} — {}",
                    icon, diag.file, diag.line, diag.message
                );
                if ui
                    .selectable_label(false, RichText::new(text).color(color))
                    .clicked()
                {
                    self.jump_to_diagnostic(diag);
                }
            }
        });
    }

    fn ui_build_log(&mut self, ui: &mut Ui) {
        if ui
            .small_button(self.lang.tr("Очистить лог", "Clear Log"))
            .clicked()
        {
            self.build_logs.clear();
        }
        ScrollArea::vertical()
            .id_salt("build_log_scroll")
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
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
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.label(lang.tr("Фильтр:", "Filter:"));
            ui.add(
                TextEdit::singleline(&mut self.board_filter)
                    .desired_width(220.0)
                    .hint_text("Arduino, Pico, RP2350, ESP32..."),
            );
        });
        ui.add_space(4.0);

        let filter = self.board_filter.to_ascii_lowercase();
        let custom_boards = self.extensions.enabled_custom_boards();

        ScrollArea::vertical()
            .id_salt("boards_catalog_scroll")
            .show(ui, |ui| {
                egui::Grid::new("boards_grid")
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.strong(lang.tr("Плата", "Board"));
                        ui.strong(lang.tr("Семейство", "Family"));
                        ui.strong(lang.tr("Чип", "MCU"));
                        ui.strong("Rust target");
                        ui.strong("C++ FQBN");
                        ui.strong(lang.tr("Прошивка", "Flash"));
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
                            ui.label(b.family.to_string());
                            ui.label(b.mcu);
                            ui.label(b.rust_target.unwrap_or("—"));
                            ui.label(b.arduino_fqbn.unwrap_or("—"));
                            ui.label(b.flash_method.to_string());
                            ui.end_row();
                        }
                        for cb in &custom_boards {
                            if !filter.is_empty()
                                && !cb.name.to_ascii_lowercase().contains(&filter)
                                && !cb.mcu.to_ascii_lowercase().contains(&filter)
                            {
                                continue;
                            }
                            if ui
                                .selectable_label(self.selected_board_id == cb.id, &cb.name)
                                .clicked()
                            {
                                self.selected_board_id = cb.id.clone();
                                self.serial_baud = cb.default_baud;
                            }
                            ui.label(format!("Plugin ({})", cb.family));
                            ui.label(&cb.mcu);
                            ui.label(cb.rust_target.as_deref().unwrap_or("—"));
                            ui.label(cb.arduino_fqbn.as_deref().unwrap_or("—"));
                            ui.label(cb.flash_method.to_string());
                            ui.end_row();
                        }
                    });
            });
    }

    fn ui_code_editor(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let snippets = self.extensions.enabled_snippets();
        let syntax_palette = self.palette.syntax;
        let accent = self.palette.accent;
        let muted = self.palette.text_muted;

        egui::CentralPanel::default().show(ctx, |ui| {
            let mut close_idx: Option<usize> = None;
            let mut snippet_to_insert: Option<String> = None;
            let mut trigger_lsp = false;

            ui.horizontal_wrapped(|ui| {
                for (idx, tab) in self.tabs.iter().enumerate() {
                    let dirty_mark = if tab.dirty { " *" } else { "" };
                    let label = format!("{}{}", tab.title, dirty_mark);
                    if ui.selectable_label(self.active_tab == idx, label).clicked() {
                        self.active_tab = idx;
                    }
                    if self.tabs.len() > 1 && ui.small_button("×").clicked() {
                        close_idx = Some(idx);
                    }
                    ui.separator();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("A+").clicked() {
                        self.settings.editor_font_size =
                            (self.settings.editor_font_size + 1.0).min(24.0);
                        let _ = self.settings.save();
                    }
                    if ui.small_button("A-").clicked() {
                        self.settings.editor_font_size =
                            (self.settings.editor_font_size - 1.0).max(10.0);
                        let _ = self.settings.save();
                    }

                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        egui::ComboBox::from_id_salt("tab_lang_switch")
                            .width(110.0)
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

                    ui.menu_button(lang.tr("⚡ Сниппеты", "⚡ Snippets"), |ui| {
                        for (plugin_name, sn) in &snippets {
                            if ui
                                .button(format!("[{}] {}", sn.language.label(), sn.title))
                                .on_hover_text(plugin_name)
                                .clicked()
                            {
                                snippet_to_insert = Some(sn.body.clone());
                                ui.close_menu();
                            }
                        }
                    });

                    if ui
                        .small_button(&self.lsp_status)
                        .on_hover_text(lang.tr(
                            "Запросить автодополнение LSP (Ctrl+Space)",
                            "Trigger LSP autocomplete (Ctrl+Space)",
                        ))
                        .clicked()
                    {
                        trigger_lsp = true;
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
            if trigger_lsp {
                self.request_lsp_completions();
            }

            ui.separator();

            // Optional LSP completions bar
            if self.show_completions && !self.lsp_completions.is_empty() {
                let mut picked_insert: Option<String> = None;
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("LSP:").strong().color(accent));
                    for item in self.lsp_completions.iter().take(12) {
                        if ui
                            .small_button(&item.label)
                            .on_hover_text(item.detail.as_deref().unwrap_or(""))
                            .clicked()
                        {
                            picked_insert = Some(item.insert_text.clone());
                        }
                    }
                    if ui.small_button("×").clicked() {
                        self.show_completions = false;
                    }
                });
                if let Some(ins) = picked_insert {
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        tab.content.push_str(&ins);
                        tab.dirty = true;
                    }
                    self.show_completions = false;
                }
                ui.separator();
            }

            let font_size = self.settings.editor_font_size;
            let Some(tab) = self.tabs.get_mut(self.active_tab) else {
                return;
            };
            let code_lang = tab.language;
            let hl_line = tab.highlighted_line;

            let line_count = tab.content.lines().count().max(1);
            let mut gutter = String::with_capacity(line_count * 6);
            for n in 1..=line_count {
                if hl_line == Some(n) {
                    gutter.push_str(&format!(">{:>3}\n", n));
                } else {
                    gutter.push_str(&format!("{:>4}\n", n));
                }
            }

            ScrollArea::both()
                .id_salt("code_editor_scroll")
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(gutter)
                                    .font(FontId::monospace(font_size))
                                    .color(muted),
                            )
                            .selectable(false),
                        );

                        let mut layouter = move |ui: &Ui, text: &str, _wrap_width: f32| {
                            let job = highlight_code(text, code_lang, font_size, syntax_palette);
                            ui.fonts(|f| f.layout_job(job))
                        };

                        let response = ui.add(
                            TextEdit::multiline(&mut tab.content)
                                .font(FontId::monospace(font_size))
                                .code_editor()
                                .desired_rows(32)
                                .desired_width(f32::INFINITY)
                                .lock_focus(true)
                                .layouter(&mut layouter),
                        );
                        if response.changed() {
                            tab.dirty = true;
                            tab.highlighted_line = None;
                        }
                    });
                });
        });
    }

    fn ui_command_palette(&mut self, ctx: &egui::Context) {
        if !self.show_command_palette {
            return;
        }
        let lang = self.lang;
        let mut open = self.show_command_palette;
        let mut run_theme: Option<String> = None;
        let mut run_cmd: Option<ferro_core::PluginCommand> = None;
        let mut insert_snip: Option<String> = None;
        let mut action_to_run: Option<&'static str> = None;

        egui::Window::new(lang.tr("⌘ Палитра команд (FerroIDE)", "⌘ Command Palette (FerroIDE)"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 64.0])
            .show(ctx, |ui| {
                let resp = ui.add(
                    TextEdit::singleline(&mut self.palette_query)
                        .desired_width(f32::INFINITY)
                        .hint_text(lang.tr(
                            "Поиск команд, тем, сниппетов и плагинов...",
                            "Search commands, themes, snippets, plugins...",
                        )),
                );
                resp.request_focus();
                ui.separator();

                let q = self.palette_query.to_ascii_lowercase();
                ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    // Built-in commands
                    for (id, label) in [
                        ("verify", lang.tr("Сборка: Проверить проект (Verify)", "Build: Verify Project")),
                        ("upload", lang.tr("Сборка: Прошить устройство (Upload)", "Build: Upload / Flash Device")),
                        ("scan", lang.tr("Устройства: Сканировать COM и UF2", "Devices: Scan COM & UF2")),
                        ("lsp", lang.tr("LSP: Автодополнение (Ctrl+Space)", "LSP: Trigger Autocomplete")),
                        ("lang_ru", "Language: Русский (RU)"),
                        ("lang_en", "Language: English (EN)"),
                        ("lang_auto", "Language: Auto (System)"),
                        ("pinout", lang.tr("Вид: Открыть распиновку плат", "View: Open Pinout Viewer")),
                        ("plotter", lang.tr("Вид: Открыть Serial Plotter", "View: Open Serial Plotter")),
                    ] {
                        if q.is_empty() || label.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, label).clicked() {
                                action_to_run = Some(id);
                            }
                        }
                    }

                    // Themes
                    for theme in &self.extensions.themes {
                        let lbl = format!("🎨 Theme: {}", theme.name);
                        if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, lbl).clicked() {
                                run_theme = Some(theme.id.clone());
                            }
                        }
                    }

                    // Plugin Commands
                    for (pname, cmd) in self.extensions.enabled_commands() {
                        let lbl = format!("🧩 [{}] {}", pname, cmd.title);
                        if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, lbl).clicked() {
                                run_cmd = Some(cmd);
                            }
                        }
                    }

                    // Plugin Snippets
                    for (pname, sn) in self.extensions.enabled_snippets() {
                        let lbl = format!("⚡ Snippet [{}]: {}", pname, sn.title);
                        if q.is_empty() || lbl.to_ascii_lowercase().contains(&q) {
                            if ui.selectable_label(false, lbl).clicked() {
                                insert_snip = Some(sn.body);
                            }
                        }
                    }
                });
            });

        self.show_command_palette = open;

        if let Some(tid) = run_theme {
            self.apply_theme(ctx, &tid);
            self.show_command_palette = false;
        }
        if let Some(cmd) = run_cmd {
            self.run_plugin_command(&cmd);
            self.show_command_palette = false;
        }
        if let Some(body) = insert_snip {
            self.insert_snippet(&body);
            self.show_command_palette = false;
        }
        if let Some(act) = action_to_run {
            self.show_command_palette = false;
            match act {
                "verify" => self.trigger_verify_or_upload(false),
                "upload" => self.trigger_verify_or_upload(true),
                "scan" => self.refresh_devices_now(),
                "lsp" => self.request_lsp_completions(),
                "lang_ru" => self.set_language_pref(LanguagePreference::Ru),
                "lang_en" => self.set_language_pref(LanguagePreference::En),
                "lang_auto" => self.set_language_pref(LanguagePreference::Auto),
                "pinout" => self.bottom_tab = BottomTab::Pinout,
                "plotter" => self.bottom_tab = BottomTab::SerialPlotter,
                _ => {}
            }
        }
    }
}

impl eframe::App for FerroApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_tasks();

        if self.serial.is_connected() || self.build_rx.is_some() || self.lib_loading {
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        // Global shortcuts
        let (save_pressed, palette_pressed, lsp_pressed, esc_pressed) = ctx.input(|i| {
            (
                i.modifiers.ctrl && i.key_pressed(egui::Key::S),
                (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::P))
                    || i.key_pressed(egui::Key::F1),
                i.modifiers.ctrl && i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if save_pressed {
            self.save_active_tab();
        }
        if palette_pressed {
            self.show_command_palette = !self.show_command_palette;
            self.palette_query.clear();
        }
        if lsp_pressed {
            self.request_lsp_completions();
        }
        if esc_pressed {
            self.show_command_palette = false;
            self.show_completions = false;
        }

        self.ui_top_toolbar(ctx);
        self.ui_bottom_panel(ctx);
        self.ui_left_sidebar(ctx);
        self.ui_code_editor(ctx);
        self.ui_command_palette(ctx);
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
