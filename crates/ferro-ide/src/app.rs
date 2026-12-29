use crate::highlight::highlight_code;
use chrono::Local;
use egui::{Color32, FontId, RichText, ScrollArea, TextEdit, Ui};
use ferro_core::board::{board_catalog, find_board_by_id};
use ferro_core::project::{builtin_templates, create_project_from_template};
use ferro_core::serial::STANDARD_BAUD_RATES;
use ferro_core::{
    BoardFamily, DetectedDevice, DeviceConfidence, DeviceConnection, DeviceScanner, LineEnding,
    ProjectLanguage, RunnerEvent, SerialDirection, SerialMonitor, TaskRunner, ToolKind,
    ToolchainReport, ToolchainScanner,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarTab {
    Devices,
    Files,
    Toolchains,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BottomTab {
    SerialMonitor,
    BuildLog,
    BoardsCatalog,
}

#[derive(Debug, Clone)]
struct EditorTab {
    title: String,
    path: Option<PathBuf>,
    content: String,
    language: ProjectLanguage,
    dirty: bool,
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

pub struct FerroApp {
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
    editor_font_size: f32,

    // Serial Monitor
    serial: SerialMonitor,
    serial_port_override: String,
    serial_baud: u32,
    serial_input: String,
    serial_ending: LineEnding,
    serial_autoscroll: bool,
    serial_timestamps: bool,

    // Build / Flash Runner
    build_logs: Vec<BuildLogLine>,
    build_rx: Option<mpsc::Receiver<RunnerEvent>>,
    build_state: BuildState,

    // UI state
    sidebar_tab: SidebarTab,
    bottom_tab: BottomTab,
    board_filter: String,
    status_message: String,
}

impl FerroApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let initial_devices = DeviceScanner::scan_all();
        let devices = Arc::new(Mutex::new(initial_devices.clone()));

        // Background hardware scanner thread (updates every 2s without blocking UI)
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

        let mut app = Self {
            devices,
            selected_device_idx,
            selected_board_id,
            toolchains,
            project_root: None,
            project_files: Vec::new(),
            tabs: vec![initial_tab],
            active_tab: 0,
            editor_font_size: 14.0,
            serial: SerialMonitor::new(),
            serial_port_override,
            serial_baud: 115200,
            serial_input: String::new(),
            serial_ending: LineEnding::Lf,
            serial_autoscroll: true,
            serial_timestamps: true,
            build_logs: Vec::new(),
            build_rx: None,
            build_state: BuildState::Idle,
            sidebar_tab: SidebarTab::Devices,
            bottom_tab: BottomTab::SerialMonitor,
            board_filter: String::new(),
            status_message: "FerroIDE готова к работе. Подключите Arduino или Raspberry Pi по USB."
                .to_string(),
        };

        app.push_build_log(
            true,
            false,
            format!(
                "FerroIDE запущена. Найдено тулчейнов: {}/{}, устройств: {}",
                app.toolchains
                    .tools
                    .iter()
                    .filter(|t| t.is_available())
                    .count(),
                app.toolchains.tools.len(),
                initial_devices.len()
            ),
        );
        app
    }

    fn current_devices(&self) -> Vec<DetectedDevice> {
        self.devices
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn refresh_devices_now(&mut self) {
        let scanned = DeviceScanner::scan_all();
        let count = scanned.len();
        if let Ok(mut g) = self.devices.lock() {
            *g = scanned;
        }
        self.status_message = format!("Сканирование завершено: найдено устройств — {}", count);
    }

    fn select_device(&mut self, idx: usize, dev: &DetectedDevice) {
        self.selected_device_idx = Some(idx);
        if let Some(board_id) = &dev.matched_board_id {
            self.selected_board_id = board_id.clone();
            if let Some(spec) = find_board_by_id(board_id) {
                self.serial_baud = spec.default_baud;
            }
        }
        if let Some(port) = dev.connection.com_port() {
            self.serial_port_override = port.to_string();
        }
        self.status_message = format!("Выбрано устройство: {}", dev.short_label());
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
        if self.build_logs.len() > 2000 {
            self.build_logs.drain(0..500);
        }
    }

    fn poll_build_runner(&mut self) {
        let mut finished = false;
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
                    self.push_build_log(false, false, line);
                }
                RunnerEvent::Stderr(line) => {
                    self.push_build_log(false, true, line);
                }
                RunnerEvent::Finished { success, exit_code } => {
                    finished = true;
                    if success {
                        self.build_state = BuildState::Succeeded;
                        self.status_message = "Сборка / прошивка успешно завершена!".to_string();
                        self.push_build_log(
                            true,
                            false,
                            format!(
                                "Успешно завершено (код {}).",
                                exit_code.unwrap_or(0)
                            ),
                        );
                    } else {
                        self.build_state = BuildState::Failed;
                        self.status_message = "Завершено с ошибкой (см. Вывод сборки).".to_string();
                        self.push_build_log(
                            true,
                            true,
                            format!(
                                "Завершено с ошибкой (код {:?}).",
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
                    self.status_message = format!("Сохранено: {}", path.display());
                    if self.project_root.is_none() {
                        if let Some(parent) = path.parent() {
                            self.set_project_root(parent.to_path_buf());
                        }
                    } else {
                        self.reload_project_files();
                    }
                }
                Err(e) => {
                    self.status_message = format!("Ошибка сохранения: {}", e);
                }
            }
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Embedded code", &["rs", "ino", "cpp", "c", "h", "hpp", "toml"])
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
        self.project_root = Some(dir);
        self.reload_project_files();
        self.sidebar_tab = SidebarTab::Files;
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
                self.tabs.push(EditorTab {
                    title,
                    path: Some(path.to_path_buf()),
                    content,
                    language,
                    dirty: false,
                });
                self.active_tab = self.tabs.len() - 1;
                self.status_message = format!("Открыт файл: {}", path.display());
            }
            Err(e) => {
                self.status_message = format!("Не удалось открыть {}: {}", path.display(), e);
            }
        }
    }

    fn load_template_in_editor(&mut self, template_id: &str, save_to_disk: bool) {
        let Some(tpl) = builtin_templates().iter().find(|t| t.id == template_id) else {
            return;
        };

        self.selected_board_id = tpl.default_board_id.to_string();

        if save_to_disk {
            if let Some(dir) = rfd::FileDialog::new()
                .set_title("Выберите папку для нового проекта FerroIDE")
                .pick_folder()
            {
                match create_project_from_template(tpl, &dir) {
                    Ok(main_path) => {
                        self.set_project_root(dir);
                        self.open_file_in_tab(&main_path);
                        self.status_message =
                            format!("Создан проект «{}» в {}", tpl.name, main_path.display());
                    }
                    Err(e) => {
                        self.status_message = format!("Ошибка создания проекта: {}", e);
                    }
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
            });
            self.active_tab = self.tabs.len() - 1;
            self.status_message = format!("Открыт шаблон «{}» (не сохранён на диск)", tpl.name);
        }
    }

    fn trigger_verify_or_upload(&mut self, upload: bool) {
        if self.build_rx.is_some() {
            self.status_message = "Уже выполняется сборка/прошивка...".to_string();
            return;
        }

        // Save active file if it already has a path
        if let Some(tab) = self.tabs.get(self.active_tab) {
            if tab.path.is_some() && tab.dirty {
                self.save_active_tab();
            }
        }

        self.bottom_tab = BottomTab::BuildLog;
        let lang = self.active_language();

        // Release COM port before uploading so avrdude / arduino-cli won't get Access Denied
        if upload && self.serial.is_connected() {
            self.serial.disconnect();
            self.push_build_log(
                true,
                false,
                "Serial Monitor временно отключён для освобождения COM-порта перед прошивкой."
                    .to_string(),
            );
        }

        match lang {
            ProjectLanguage::Cpp => self.run_cpp_build(upload),
            ProjectLanguage::Rust => self.run_rust_build(upload),
        }
    }

    fn run_cpp_build(&mut self, upload: bool) {
        let Some(cli_path) = self.toolchains.path_of(ToolKind::ArduinoCli).map(Path::to_path_buf)
        else {
            self.push_build_log(
                true,
                true,
                "arduino-cli не найден! Установите Arduino CLI или Arduino IDE (см. вкладку «Тулчейны»)."
                    .to_string(),
            );
            self.build_state = BuildState::Failed;
            return;
        };

        let Some(board) = find_board_by_id(&self.selected_board_id) else {
            self.push_build_log(true, true, "Не выбрана плата.".to_string());
            return;
        };

        let Some(fqbn) = board.arduino_fqbn else {
            self.push_build_log(
                true,
                true,
                format!(
                    "Плата «{}» не использует Arduino FQBN (для Linux SBC поддержка будет в Этапе 6).",
                    board.name
                ),
            );
            return;
        };

        // Ensure sketch folder exists (if unsaved, write to temp sketch dir so Verify works immediately!)
        let sketch_dir = if let Some(path) = self.tabs.get(self.active_tab).and_then(|t| t.path.clone()) {
            path.parent().map(Path::to_path_buf)
        } else {
            let tmp = std::env::temp_dir().join("ferro_ide_scratch_sketch");
            let _ = std::fs::create_dir_all(&tmp);
            let ino = tmp.join("ferro_ide_scratch_sketch.ino");
            if let Some(tab) = self.tabs.get(self.active_tab) {
                let _ = std::fs::write(&ino, &tab.content);
            }
            Some(tmp)
        };

        let Some(sketch_dir) = sketch_dir else {
            return;
        };

        let mut args = vec![
            "compile".to_string(),
            "--fqbn".to_string(),
            fqbn.to_string(),
        ];

        if upload {
            let port = self.serial_port_override.trim();
            if port.is_empty() {
                self.push_build_log(
                    true,
                    true,
                    "Для прошивки выберите устройство / COM-порт!".to_string(),
                );
                self.build_state = BuildState::Failed;
                return;
            }
            args.push("--upload".to_string());
            args.push("-p".to_string());
            args.push(port.to_string());
        }

        args.push(sketch_dir.display().to_string());
        self.build_rx = Some(TaskRunner::spawn(cli_path, args, None));
        self.status_message = if upload {
            format!("Компиляция и прошивка C++ ({})...", board.name)
        } else {
            format!("Проверка C++ кода ({})...", board.name)
        };
    }

    fn run_rust_build(&mut self, upload: bool) {
        let Some(cargo_path) = self.toolchains.path_of(ToolKind::Cargo).map(Path::to_path_buf) else {
            self.push_build_log(true, true, "cargo не найден!".to_string());
            self.build_state = BuildState::Failed;
            return;
        };

        let Some(root) = self.project_root.clone() else {
            self.push_build_log(
                true,
                true,
                "Сохраните Rust-проект в папку с Cargo.toml (кнопка «Новый проект» -> Rust шаблон)."
                    .to_string(),
            );
            self.build_state = BuildState::Failed;
            return;
        };

        if !root.join("Cargo.toml").is_file() {
            self.push_build_log(
                true,
                true,
                format!("В папке {} не найден Cargo.toml.", root.display()),
            );
            self.build_state = BuildState::Failed;
            return;
        }

        let args = if upload {
            self.push_build_log(
                true,
                false,
                "Запуск `cargo run --release` (полноценный мастер прошивки AVR/UF2/probe-rs будет расширен в Этапе 3)."
                    .to_string(),
            );
            vec!["run".to_string(), "--release".to_string()]
        } else {
            vec!["check".to_string()]
        };

        self.build_rx = Some(TaskRunner::spawn(cargo_path, args, Some(root)));
        self.status_message = if upload {
            "Сборка и прошивка Rust проекта...".to_string()
        } else {
            "Проверка Rust проекта (cargo check)...".to_string()
        };
    }

    fn ui_top_toolbar(&mut self, ctx: &egui::Context) {
        let devices = self.current_devices();

        egui::TopBottomPanel::top("top_toolbar")
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(24, 27, 34))
                    .inner_margin(egui::Margin::symmetric(10, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("FerroIDE")
                            .strong()
                            .size(16.0)
                            .color(Color32::from_rgb(245, 130, 62)),
                    );

                    let lang = self.active_language();
                    let lang_color = match lang {
                        ProjectLanguage::Rust => Color32::from_rgb(235, 115, 58),
                        ProjectLanguage::Cpp => Color32::from_rgb(76, 158, 240),
                    };
                    ui.label(
                        RichText::new(format!("[{}]", lang.label()))
                            .strong()
                            .color(lang_color),
                    );

                    ui.separator();

                    // Build / Upload buttons
                    let busy = self.build_rx.is_some();
                    if ui
                        .add_enabled(!busy, egui::Button::new("✓ Проверить"))
                        .on_hover_text("Скомпилировать проект без прошивки (Verify)")
                        .clicked()
                    {
                        self.trigger_verify_or_upload(false);
                    }

                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(
                                RichText::new("⚡ Прошить").color(Color32::from_rgb(255, 226, 160)),
                            ),
                        )
                        .on_hover_text("Собрать и загрузить прошивку на выбранную плату")
                        .clicked()
                    {
                        self.trigger_verify_or_upload(true);
                    }

                    ui.separator();

                    // Board selector
                    let current_board_name = find_board_by_id(&self.selected_board_id)
                        .map(|b| b.name)
                        .unwrap_or("Выберите плату");
                    egui::ComboBox::from_id_salt("board_selector")
                        .width(220.0)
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
                                        .color(Color32::from_rgb(150, 170, 200)),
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
                                    }
                                }
                                ui.separator();
                            }
                        });

                    // Device / COM port selector
                    let selected_dev_label = self
                        .selected_device_idx
                        .and_then(|i| devices.get(i))
                        .map(DetectedDevice::short_label)
                        .unwrap_or_else(|| {
                            if devices.is_empty() {
                                "Нет подключённых плат".to_string()
                            } else {
                                "Выберите устройство / COM".to_string()
                            }
                        });

                    egui::ComboBox::from_id_salt("device_selector")
                        .width(240.0)
                        .selected_text(selected_dev_label)
                        .show_ui(ui, |ui| {
                            if devices.is_empty() {
                                ui.label("Подключённые платы не найдены");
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
                        .on_hover_text("Обновить список COM-портов и UF2-дисков")
                        .clicked()
                    {
                        self.refresh_devices_now();
                    }

                    ui.separator();

                    // Project menu
                    ui.menu_button("📄 Новый проект", |ui| {
                        ui.label(RichText::new("Открыть в редакторе (песочница):").small());
                        for tpl in builtin_templates() {
                            if ui.button(tpl.name).clicked() {
                                self.load_template_in_editor(tpl.id, false);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label(RichText::new("Создать папку проекта на диске:").small());
                        for tpl in builtin_templates() {
                            if ui.button(format!("📁 {}", tpl.name)).clicked() {
                                self.load_template_in_editor(tpl.id, true);
                                ui.close_menu();
                            }
                        }
                    });

                    if ui.button("📂 Открыть").clicked() {
                        self.open_folder_dialog();
                    }
                    if ui.button("📄 Файл").clicked() {
                        self.open_file_dialog();
                    }
                    if ui.button("💾 Сохранить").clicked() {
                        self.save_active_tab();
                    }
                });
            });
    }

    fn ui_left_sidebar(&mut self, ctx: &egui::Context) {
        let devices = self.current_devices();

        egui::SidePanel::left("left_sidebar")
            .resizable(true)
            .default_width(290.0)
            .min_width(210.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.sidebar_tab,
                        SidebarTab::Devices,
                        format!("🔌 Платы ({})", devices.len()),
                    );
                    ui.selectable_value(&mut self.sidebar_tab, SidebarTab::Files, "📁 Файлы");
                    ui.selectable_value(
                        &mut self.sidebar_tab,
                        SidebarTab::Toolchains,
                        "🔧 Тулчейны",
                    );
                });
                ui.separator();

                match self.sidebar_tab {
                    SidebarTab::Devices => self.ui_devices_panel(ui, &devices),
                    SidebarTab::Files => self.ui_files_panel(ui),
                    SidebarTab::Toolchains => self.ui_toolchains_panel(ui),
                }
            });
    }

    fn ui_devices_panel(&mut self, ui: &mut Ui, devices: &[DetectedDevice]) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Автопоиск каждые 2 сек").small().weak());
            if ui.small_button("Сканировать").clicked() {
                self.refresh_devices_now();
            }
        });
        ui.add_space(4.0);

        ScrollArea::vertical().show(ui, |ui| {
            if devices.is_empty() {
                ui.group(|ui| {
                    ui.label(
                        RichText::new("Подключённые платы не обнаружены")
                            .strong()
                            .color(Color32::from_rgb(230, 180, 110)),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "• Подключите Arduino (Uno, Nano, Mega, Leonardo, R4) по USB — COM-порт появится автоматически.\n\
                             • Для Raspberry Pi Pico / Pico 2 в режиме прошивки зажмите кнопку BOOTSEL при подключении USB — определится UF2-диск.",
                        )
                        .small()
                        .weak(),
                    );
                });
                return;
            }

            for (idx, dev) in devices.iter().enumerate() {
                let is_selected = self.selected_device_idx == Some(idx);
                let stroke_color = if is_selected {
                    Color32::from_rgb(245, 130, 62)
                } else {
                    Color32::from_rgb(56, 62, 74)
                };

                egui::Frame::NONE
                    .fill(Color32::from_rgb(30, 34, 42))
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
                            ui.label(
                                RichText::new(dev.connection.display_label())
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                        });

                        ui.label(RichText::new(&dev.display_name).size(13.0));

                        if let Some(vp) = dev.vid_pid_hex() {
                            ui.label(RichText::new(format!("USB VID:PID {}", vp)).small().weak());
                        }
                        if let Some(m) = &dev.manufacturer {
                            ui.label(RichText::new(format!("Производитель: {}", m)).small().weak());
                        }
                        if let Some(note) = &dev.notes {
                            ui.label(RichText::new(note).small().color(Color32::from_rgb(160, 178, 204)));
                        }

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.small_button("Выбрать").clicked() {
                                self.select_device(idx, dev);
                            }
                            if let DeviceConnection::SerialPort(port) = &dev.connection {
                                if ui.small_button("Открыть Serial").clicked() {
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
        if let Some(root) = self.project_root.clone() {
            ui.label(RichText::new(root.display().to_string()).small().strong());
            if ui.small_button("Обновить дерево").clicked() {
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
            ui.label("Папка проекта не открыта.");
            ui.add_space(6.0);
            if ui.button("📂 Открыть папку проекта").clicked() {
                self.open_folder_dialog();
            }
            ui.separator();
            ui.label(RichText::new("Быстрые шаблоны:").strong());
            for tpl in builtin_templates() {
                if ui.button(tpl.name).clicked() {
                    self.load_template_in_editor(tpl.id, false);
                }
            }
        }
    }

    fn ui_toolchains_panel(&mut self, ui: &mut Ui) {
        if ui.small_button("🔄 Перепроверить тулчейны").clicked() {
            self.toolchains = ToolchainScanner::scan();
            self.status_message = "Проверка тулчейнов обновлена.".to_string();
        }
        ui.separator();

        ScrollArea::vertical().show(ui, |ui| {
            for tool in &self.toolchains.tools {
                ui.horizontal(|ui| {
                    if tool.is_available() {
                        ui.label(RichText::new("●").color(Color32::from_rgb(90, 210, 120)));
                    } else {
                        ui.label(RichText::new("○").color(Color32::from_rgb(220, 110, 100)));
                    }
                    ui.label(RichText::new(tool.kind.display_name()).strong().size(12.5));
                });

                if let Some(ver) = &tool.version {
                    ui.label(RichText::new(ver).small().weak());
                } else {
                    ui.label(
                        RichText::new(format!("Установка: {}", tool.kind.install_hint()))
                            .small()
                            .color(Color32::from_rgb(210, 165, 110)),
                    );
                }
                ui.add_space(4.0);
            }

            ui.separator();
            ui.label(
                RichText::new(format!(
                    "Rust targets ({}):",
                    self.toolchains.rust_targets.len()
                ))
                .strong(),
            );
            for t in &self.toolchains.rust_targets {
                ui.label(RichText::new(format!("• {}", t)).small());
            }
        });
    }

    fn ui_bottom_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("bottom_panel")
            .resizable(true)
            .default_height(240.0)
            .min_height(140.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let serial_label = if self.serial.is_connected() {
                        "📟 Serial Monitor (ON)"
                    } else {
                        "📟 Serial Monitor"
                    };
                    ui.selectable_value(&mut self.bottom_tab, BottomTab::SerialMonitor, serial_label);

                    let build_label = match self.build_state {
                        BuildState::Idle => "🔨 Вывод сборки",
                        BuildState::Running => "🔨 Сборка... ⏳",
                        BuildState::Succeeded => "🔨 Сборка ✓",
                        BuildState::Failed => "🔨 Сборка ✗",
                    };
                    ui.selectable_value(&mut self.bottom_tab, BottomTab::BuildLog, build_label);

                    ui.selectable_value(
                        &mut self.bottom_tab,
                        BottomTab::BoardsCatalog,
                        format!("📋 Каталог плат ({})", board_catalog().len()),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(&self.status_message).small().weak());
                    });
                });
                ui.separator();

                match self.bottom_tab {
                    BottomTab::SerialMonitor => self.ui_serial_monitor(ui),
                    BottomTab::BuildLog => self.ui_build_log(ui),
                    BottomTab::BoardsCatalog => self.ui_boards_catalog(ui),
                }
            });
    }

    fn ui_serial_monitor(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Порт:");
            ui.add(
                TextEdit::singleline(&mut self.serial_port_override)
                    .desired_width(95.0)
                    .hint_text("COM3"),
            );

            ui.label("Бод:");
            egui::ComboBox::from_id_salt("baud_combo")
                .width(88.0)
                .selected_text(self.serial_baud.to_string())
                .show_ui(ui, |ui| {
                    for &rate in STANDARD_BAUD_RATES {
                        ui.selectable_value(&mut self.serial_baud, rate, rate.to_string());
                    }
                });

            if self.serial.is_connected() {
                if ui
                    .button(RichText::new("■ Отключить").color(Color32::from_rgb(245, 120, 120)))
                    .clicked()
                {
                    self.serial.disconnect();
                }
                if ui
                    .button("↺ DTR Reset")
                    .on_hover_text("Перезагрузить плату импульсом DTR")
                    .clicked()
                {
                    if let Err(e) = self.serial.pulse_dtr_reset() {
                        self.status_message = e.to_string();
                    }
                }
            } else if ui
                .button(RichText::new("▶ Подключить").color(Color32::from_rgb(110, 225, 140)))
                .clicked()
            {
                let port = self.serial_port_override.trim().to_string();
                if port.is_empty() {
                    self.status_message = "Укажите COM-порт для подключения Serial Monitor.".into();
                } else if let Err(e) = self.serial.connect(&port, self.serial_baud) {
                    self.status_message = e.to_string();
                } else {
                    self.status_message =
                        format!("Serial Monitor подключён к {} @ {}", port, self.serial_baud);
                }
            }

            if ui.button("Очистить").clicked() {
                self.serial.clear();
            }

            ui.checkbox(&mut self.serial_autoscroll, "Автоскролл");
            ui.checkbox(&mut self.serial_timestamps, "Время");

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

        // Input bar at bottom of serial monitor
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
                        SerialDirection::Rx => ("< ", Color32::from_rgb(215, 232, 245)),
                        SerialDirection::Tx => ("> ", Color32::from_rgb(130, 225, 155)),
                        SerialDirection::System => ("* ", Color32::from_rgb(145, 165, 195)),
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
                    .hint_text("Отправить сообщение на устройство..."),
            );
            let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            egui::ComboBox::from_id_salt("line_ending_combo")
                .width(105.0)
                .selected_text(self.serial_ending.label())
                .show_ui(ui, |ui| {
                    for &ending in LineEnding::all() {
                        ui.selectable_value(&mut self.serial_ending, ending, ending.label());
                    }
                });

            if (ui.button("Отправить").clicked() || enter_pressed) && !self.serial_input.is_empty()
            {
                let msg = std::mem::take(&mut self.serial_input);
                if let Err(e) = self.serial.send_text(&msg, self.serial_ending) {
                    self.status_message = e.to_string();
                }
                resp.request_focus();
            }
        });
    }

    fn ui_build_log(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.small_button("Очистить лог").clicked() {
                self.build_logs.clear();
            }
        });
        ScrollArea::vertical()
            .id_salt("build_log_scroll")
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                for line in &self.build_logs {
                    let color = if line.is_error {
                        Color32::from_rgb(245, 120, 115)
                    } else if line.is_system {
                        Color32::from_rgb(130, 185, 245)
                    } else {
                        Color32::from_rgb(215, 220, 230)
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
        ui.horizontal(|ui| {
            ui.label("Фильтр:");
            ui.add(
                TextEdit::singleline(&mut self.board_filter)
                    .desired_width(220.0)
                    .hint_text("Arduino, Pico, RP2350, ESP32..."),
            );
        });
        ui.add_space(4.0);

        let filter = self.board_filter.to_ascii_lowercase();
        ScrollArea::vertical()
            .id_salt("boards_catalog_scroll")
            .show(ui, |ui| {
                egui::Grid::new("boards_grid")
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.strong("Плата");
                        ui.strong("Семейство");
                        ui.strong("Чип");
                        ui.strong("Rust target");
                        ui.strong("C++ FQBN");
                        ui.strong("Прошивка");
                        ui.end_row();

                        for b in board_catalog() {
                            if !filter.is_empty()
                                && !b.name.to_ascii_lowercase().contains(&filter)
                                && !b.mcu.to_ascii_lowercase().contains(&filter)
                                && !b.family.to_string().to_ascii_lowercase().contains(&filter)
                            {
                                continue;
                            }
                            if ui
                                .selectable_label(self.selected_board_id == b.id, b.name)
                                .clicked()
                            {
                                self.selected_board_id = b.id.to_string();
                                self.serial_baud = b.default_baud;
                            }
                            ui.label(b.family.to_string());
                            ui.label(b.mcu);
                            ui.label(b.rust_target.unwrap_or("—"));
                            ui.label(b.arduino_fqbn.unwrap_or("—"));
                            ui.label(b.flash_method.to_string());
                            ui.end_row();
                        }
                    });
            });
    }

    fn ui_code_editor(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            // Tabs bar
            let mut close_idx: Option<usize> = None;
            ui.horizontal_wrapped(|ui| {
                for (idx, tab) in self.tabs.iter().enumerate() {
                    let dirty_mark = if tab.dirty { " *" } else { "" };
                    let label = format!("{}{}", tab.title, dirty_mark);
                    if ui
                        .selectable_label(self.active_tab == idx, label)
                        .clicked()
                    {
                        self.active_tab = idx;
                    }
                    if self.tabs.len() > 1 && ui.small_button("×").clicked() {
                        close_idx = Some(idx);
                    }
                    ui.separator();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("A+").clicked() {
                        self.editor_font_size = (self.editor_font_size + 1.0).min(24.0);
                    }
                    if ui.small_button("A-").clicked() {
                        self.editor_font_size = (self.editor_font_size - 1.0).max(10.0);
                    }
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        egui::ComboBox::from_id_salt("tab_lang_switch")
                            .width(115.0)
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

            ui.separator();

            let font_size = self.editor_font_size;
            let Some(tab) = self.tabs.get_mut(self.active_tab) else {
                return;
            };
            let lang = tab.language;

            let line_count = tab.content.lines().count().max(1);
            let mut gutter = String::with_capacity(line_count * 5);
            for n in 1..=line_count {
                gutter.push_str(&format!("{:>4}\n", n));
            }

            ScrollArea::both()
                .id_salt("code_editor_scroll")
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(gutter)
                                    .font(FontId::monospace(font_size))
                                    .color(Color32::from_rgb(95, 106, 125)),
                            )
                            .selectable(false),
                        );

                        let mut layouter =
                            move |ui: &Ui, text: &str, _wrap_width: f32| {
                                let job = highlight_code(text, lang, font_size);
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
                        }
                    });
                });
        });
    }
}

impl eframe::App for FerroApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_build_runner();

        // Repaint periodically while serial monitor or build process is active
        if self.serial.is_connected() || self.build_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        // Ctrl+S shortcut
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.save_active_tab();
        }

        self.ui_top_toolbar(ctx);
        self.ui_bottom_panel(ctx);
        self.ui_left_sidebar(ctx);
        self.ui_code_editor(ctx);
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
