use crate::icons::{icon_button, icon_button_sized, toggle_switch, Icon};
use crate::theme_ui::UiPalette;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2};
use ferro_core::serial::STANDARD_BAUD_RATES;
use ferro_core::{
    generate_mcp_client_config, AppSettings, ExtensionRegistry, LanguagePreference, UiLanguage,
};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    General,
    LanguageUi,
    Themes,
    Editor,
    Lsp,
    Hardware,
    SerialPlotter,
    RemoteSsh,
    Plugins,
    McpAi,
    About,
}

struct PageMeta {
    page: SettingsPage,
    ru: &'static str,
    en: &'static str,
    is_child: bool,
    keywords: &'static str,
}

const PAGES: &[PageMeta] = &[
    PageMeta {
        page: SettingsPage::General,
        ru: "Общие",
        en: "General",
        is_child: false,
        keywords: "общие general язык language тема theme интерфейс ui настройки settings",
    },
    PageMeta {
        page: SettingsPage::LanguageUi,
        ru: "Язык и интерфейс",
        en: "Language & UI",
        is_child: true,
        keywords: "язык language русский english auto локаль locale",
    },
    PageMeta {
        page: SettingsPage::Themes,
        ru: "Темы оформления",
        en: "Color Themes",
        is_child: true,
        keywords: "тема theme dark light dracula nord tokyo vscode json импорт цвета colors",
    },
    PageMeta {
        page: SettingsPage::Editor,
        ru: "Редактор",
        en: "Editor",
        is_child: false,
        keywords: "редактор editor шрифт font размер size подсветка syntax",
    },
    PageMeta {
        page: SettingsPage::Lsp,
        ru: "LSP и автодополнение",
        en: "LSP & Intelligence",
        is_child: true,
        keywords: "lsp rust-analyzer clangd автодополнение autocomplete диагностика diagnostics",
    },
    PageMeta {
        page: SettingsPage::Hardware,
        ru: "Железо и прошивка",
        en: "Hardware & Flash",
        is_child: false,
        keywords: "железо hardware arduino raspberry pi pico прошивка flash serial baud ssh",
    },
    PageMeta {
        page: SettingsPage::SerialPlotter,
        ru: "Serial и плоттер",
        en: "Serial & Plotter",
        is_child: true,
        keywords: "serial monitor com порт baud скорость автоподключение reconnect плоттер plotter",
    },
    PageMeta {
        page: SettingsPage::RemoteSsh,
        ru: "Raspberry Pi SSH",
        en: "Raspberry Pi SSH",
        is_child: true,
        keywords: "raspberry pi ssh scp remote host user key linux sbc deploy",
    },
    PageMeta {
        page: SettingsPage::Plugins,
        ru: "Плагины и расширения",
        en: "Plugins & Extensions",
        is_child: false,
        keywords: "плагины plugins расширения extensions vscode json snippets commands boards hooks",
    },
    PageMeta {
        page: SettingsPage::McpAi,
        ru: "AI и MCP-сервер",
        en: "AI & MCP Server",
        is_child: false,
        keywords: "ai mcp model context protocol server bridge порт port claude cursor antigravity codex cli нейросеть",
    },
    PageMeta {
        page: SettingsPage::About,
        ru: "О программе",
        en: "About FerroIDE",
        is_child: false,
        keywords: "о программе about version версия rust egui ferro",
    },
];

pub struct SettingsActions {
    pub close: bool,
    pub apply_theme: Option<String>,
    pub set_lang: Option<LanguagePreference>,
    pub reload_extensions: bool,
    pub import_theme_json: bool,
    pub install_plugin_json: bool,
    pub scaffold_plugin: Option<String>,
    pub toggle_plugin: Option<(String, bool)>,
    pub open_file: Option<PathBuf>,
    pub restart_mcp_bridge: bool,
    pub copy_mcp_config: bool,
    pub settings_changed: bool,
}

impl Default for SettingsActions {
    fn default() -> Self {
        Self {
            close: false,
            apply_theme: None,
            set_lang: None,
            reload_extensions: false,
            import_theme_json: false,
            install_plugin_json: false,
            scaffold_plugin: None,
            toggle_plugin: None,
            open_file: None,
            restart_mcp_bridge: false,
            copy_mcp_config: false,
            settings_changed: false,
        }
    }
}

pub struct SettingsDialogState {
    pub open: bool,
    pub page: SettingsPage,
    pub search: String,
    pub new_plugin_id: String,
    pub mcp_port_text: String,
}

impl SettingsDialogState {
    pub fn new(mcp_port: u16) -> Self {
        Self {
            open: false,
            page: SettingsPage::LanguageUi,
            search: String::new(),
            new_plugin_id: "my-ferro-plugin".to_string(),
            mcp_port_text: mcp_port.to_string(),
        }
    }
}

/// Renders the `dpxrs-ws`-style Settings view (floating card or full-window expanded mode,
/// left 2-level searchable SectionTree with match count pills, right SettingCards & SettingRows).
#[allow(clippy::too_many_arguments)]
pub fn show_settings_view(
    ctx: &egui::Context,
    state: &mut SettingsDialogState,
    settings: &mut AppSettings,
    extensions: &ExtensionRegistry,
    lang: UiLanguage,
    palette: &UiPalette,
    mcp_running: bool,
    mcp_requests: u64,
) -> SettingsActions {
    let mut actions = SettingsActions::default();
    if !state.open {
        return actions;
    }

    let screen = ctx.screen_rect();
    let forced_expand = screen.width() < 1100.0 || screen.height() < 640.0;
    let expanded = settings.settings_expanded || forced_expand;

    // Dimmed backdrop behind floating card (like `dpxrs-ws` FloatingCard smoke)
    if !expanded {
        egui::Area::new(egui::Id::new("settings_backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Middle)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 145));
                if resp.clicked() {
                    actions.close = true;
                }
            });
    }

    let card_rect = if expanded {
        Rect::from_min_max(Pos2::new(screen.left(), screen.top() + 42.0), screen.max)
    } else {
        let size = Vec2::new(
            (screen.width() - 96.0).clamp(840.0, 1180.0),
            (screen.height() - 96.0).clamp(520.0, 760.0),
        );
        Rect::from_center_size(screen.center(), size)
    };

    let rounding = if expanded {
        CornerRadius::ZERO
    } else {
        CornerRadius::same(12)
    };

    egui::Area::new(egui::Id::new("settings_surface"))
        .fixed_pos(card_rect.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_min_size(card_rect.size());
            ui.set_max_size(card_rect.size());

            egui::Frame::NONE
                .fill(palette.bg_window)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(rounding)
                .shadow(if expanded {
                    egui::Shadow::NONE
                } else {
                    egui::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 2,
                        color: Color32::from_black_alpha(120),
                    }
                })
                .show(ui, |ui| {
                    ui.set_min_size(card_rect.size());
                    ui.set_max_size(card_rect.size());

                    // Header bar
                    egui::Frame::NONE
                        .fill(palette.bg_toolbar)
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if icon_button(
                                    ui,
                                    Icon::Back,
                                    palette,
                                    false,
                                    true,
                                    None,
                                    lang.tr("Закрыть настройки (Esc)", "Close settings (Esc)"),
                                )
                                .clicked()
                                {
                                    actions.close = true;
                                }
                                ui.label(
                                    RichText::new(lang.tr("Настройки", "Settings"))
                                        .strong()
                                        .size(16.0),
                                );

                                ui.add_space(12.0);
                                // Global settings search field
                                ui.horizontal(|ui| {
                                    let resp = ui.add(
                                        TextEdit::singleline(&mut state.search)
                                            .desired_width(280.0)
                                            .hint_text(lang.tr(
                                                "Поиск по параметрам...",
                                                "Search settings...",
                                            )),
                                    );
                                    if !state.search.is_empty()
                                        && icon_button_sized(
                                            ui,
                                            Icon::Close,
                                            24.0,
                                            palette,
                                            false,
                                            true,
                                            None,
                                            lang.tr("Очистить поиск", "Clear search"),
                                        )
                                        .clicked()
                                    {
                                        state.search.clear();
                                        resp.request_focus();
                                    }
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_button(
                                            ui,
                                            Icon::Close,
                                            palette,
                                            false,
                                            true,
                                            None,
                                            lang.tr("Закрыть", "Close"),
                                        )
                                        .clicked()
                                        {
                                            actions.close = true;
                                        }
                                        if !forced_expand {
                                            let exp_icon = if settings.settings_expanded {
                                                Icon::Collapse
                                            } else {
                                                Icon::Expand
                                            };
                                            let tip = if settings.settings_expanded {
                                                lang.tr("Свернуть в карточку", "Restore floating card")
                                            } else {
                                                lang.tr("Развернуть на всё окно", "Expand to full window")
                                            };
                                            if icon_button(
                                                ui,
                                                exp_icon,
                                                palette,
                                                false,
                                                true,
                                                None,
                                                tip,
                                            )
                                            .clicked()
                                            {
                                                settings.settings_expanded =
                                                    !settings.settings_expanded;
                                                actions.settings_changed = true;
                                            }
                                        }
                                    },
                                );
                            });
                        });

                    ui.separator();

                    // Main 2-column body: Left SectionTree (256px) + Right Page
                    let body_h = (card_rect.height() - 58.0).max(200.0);
                    ui.horizontal_top(|ui| {
                        // Left SectionTree column
                        egui::Frame::NONE
                            .fill(palette.bg_panel)
                            .inner_margin(egui::Margin::symmetric(10, 12))
                            .show(ui, |ui| {
                                ui.set_width(248.0);
                                ui.set_min_height(body_h);
                                show_section_tree(ui, state, lang, palette);
                            });

                        ui.separator();

                        // Right page content
                        let page_w = (card_rect.width() - 284.0).max(340.0);
                        ScrollArea::vertical()
                            .id_salt("settings_page_scroll")
                            .max_height(body_h)
                            .show(ui, |ui| {
                                ui.set_width(page_w);
                                egui::Frame::NONE
                                    .inner_margin(egui::Margin::symmetric(22, 16))
                                    .show(ui, |ui| {
                                        ui.set_max_width(820.0);
                                        show_page_content(
                                            ui,
                                            state,
                                            settings,
                                            extensions,
                                            lang,
                                            palette,
                                            mcp_running,
                                            mcp_requests,
                                            &mut actions,
                                        );
                                    });
                            });
                    });
                });
        });

    actions
}

fn match_count(meta: &PageMeta, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let hay = format!("{} {} {}", meta.ru, meta.en, meta.keywords).to_ascii_lowercase();
    needle
        .split_whitespace()
        .filter(|tok| hay.contains(&tok.to_ascii_lowercase()))
        .count()
}

fn show_section_tree(
    ui: &mut Ui,
    state: &mut SettingsDialogState,
    lang: UiLanguage,
    palette: &UiPalette,
) {
    let needle = state.search.trim().to_string();

    ScrollArea::vertical()
        .id_salt("settings_tree_scroll")
        .show(ui, |ui| {
            for meta in PAGES {
                let hits = match_count(meta, &needle);
                let dimmed = !needle.is_empty() && hits == 0;
                let selected = state.page == meta.page;

                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 34.0),
                    Sense::click(),
                );
                if resp.clicked() {
                    state.page = meta.page;
                }

                if ui.is_rect_visible(rect) {
                    if selected {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.accent.gamma_multiply(0.18),
                        );
                        let pill = Rect::from_min_max(
                            Pos2::new(rect.left() + 2.0, rect.top() + 7.0),
                            Pos2::new(rect.left() + 5.0, rect.bottom() - 7.0),
                        );
                        ui.painter()
                            .rect_filled(pill, CornerRadius::same(2), palette.accent);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.border.gamma_multiply(0.35),
                        );
                    }

                    let indent = if meta.is_child { 30.0 } else { 14.0 };
                    let text_color = if selected {
                        palette.text_primary
                    } else if dimmed {
                        palette.text_muted.gamma_multiply(0.45)
                    } else if meta.is_child {
                        palette.text_primary.gamma_multiply(0.85)
                    } else {
                        palette.text_primary
                    };

                    ui.painter().text(
                        Pos2::new(rect.left() + indent, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        lang.tr(meta.ru, meta.en),
                        FontId::proportional(if meta.is_child { 13.0 } else { 13.5 }),
                        text_color,
                    );

                    // Match count pill capsule (exact `dpxrs-ws` SectionTree detail!)
                    if hits > 0 {
                        let cap = Rect::from_center_size(
                            Pos2::new(rect.right() - 16.0, rect.center().y),
                            Vec2::new(22.0, 18.0),
                        );
                        ui.painter().rect_filled(
                            cap,
                            CornerRadius::same(9),
                            palette.accent.gamma_multiply(0.28),
                        );
                        ui.painter().text(
                            cap.center(),
                            egui::Align2::CENTER_CENTER,
                            hits.to_string(),
                            FontId::proportional(11.0),
                            palette.accent,
                        );
                    }
                }
            }
        });
}

fn setting_card(
    ui: &mut Ui,
    palette: &UiPalette,
    heading: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    ui.label(
        RichText::new(heading)
            .strong()
            .size(13.5)
            .color(palette.accent),
    );
    ui.add_space(6.0);
    egui::Frame::NONE
        .fill(palette.bg_card)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui);
        });
    ui.add_space(16.0);
}

fn setting_row(
    ui: &mut Ui,
    palette: &UiPalette,
    needle: &str,
    title: &str,
    description: &str,
    control: impl FnOnce(&mut Ui),
) {
    let matched = !needle.is_empty()
        && format!("{} {}", title, description)
            .to_ascii_lowercase()
            .contains(&needle.to_ascii_lowercase());

    let frame = if matched {
        egui::Frame::NONE
            .fill(palette.accent.gamma_multiply(0.10))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(egui::Margin::symmetric(6, 5))
    } else {
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(2, 5))
    };

    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 220.0).max(200.0));
                ui.label(RichText::new(title).strong().size(13.5));
                if !description.is_empty() {
                    ui.label(RichText::new(description).small().color(palette.text_muted));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                control(ui);
            });
        });
    });
    ui.separator();
}

#[allow(clippy::too_many_arguments)]
fn show_page_content(
    ui: &mut Ui,
    state: &mut SettingsDialogState,
    settings: &mut AppSettings,
    extensions: &ExtensionRegistry,
    lang: UiLanguage,
    palette: &UiPalette,
    mcp_running: bool,
    mcp_requests: u64,
    actions: &mut SettingsActions,
) {
    let needle = state.search.trim().to_string();

    match state.page {
        SettingsPage::General | SettingsPage::LanguageUi => {
            setting_card(
                ui,
                palette,
                lang.tr("Язык и локализация", "Language & Localization"),
                |ui| {
                    setting_row(
                        ui,
                        palette,
                        &needle,
                        lang.tr("Язык интерфейса", "Interface Language"),
                        lang.tr(
                            "По умолчанию определяется из системы: Русский для RU-локали, Английский для остальных.",
                            "Auto-detected from OS locale: Russian for RU locales, English for all others.",
                        ),
                        |ui| {
                            egui::ComboBox::from_id_salt("settings_lang_combo")
                                .width(170.0)
                                .selected_text(settings.language_pref.label(lang))
                                .show_ui(ui, |ui| {
                                    for pref in [
                                        LanguagePreference::Auto,
                                        LanguagePreference::Ru,
                                        LanguagePreference::En,
                                    ] {
                                        if ui
                                            .selectable_label(
                                                settings.language_pref == pref,
                                                pref.label(lang),
                                            )
                                            .clicked()
                                        {
                                            actions.set_lang = Some(pref);
                                        }
                                    }
                                });
                        },
                    );
                },
            );

            if state.page == SettingsPage::General {
                show_themes_card(ui, settings, extensions, lang, palette, &needle, actions);
            }
        }
        SettingsPage::Themes => {
            show_themes_card(ui, settings, extensions, lang, palette, &needle, actions);
        }
        SettingsPage::Editor => {
            setting_card(
                ui,
                palette,
                lang.tr("Отображение кода", "Code Display"),
                |ui| {
                    setting_row(
                        ui,
                        palette,
                        &needle,
                        lang.tr("Размер шрифта редактора", "Editor Font Size"),
                        lang.tr(
                            "Размер моноширинного шрифта для Rust и C++ кода (px).",
                            "Monospace font size for Rust and C++ code (px).",
                        ),
                        |ui| {
                            if ui
                                .add(egui::Slider::new(&mut settings.editor_font_size, 10.0..=24.0))
                                .changed()
                            {
                                actions.settings_changed = true;
                            }
                        },
                    );
                },
            );
            show_lsp_card(ui, settings, lang, palette, &needle, actions);
        }
        SettingsPage::Lsp => {
            show_lsp_card(ui, settings, lang, palette, &needle, actions);
        }
        SettingsPage::Hardware | SettingsPage::SerialPlotter => {
            setting_card(
                ui,
                palette,
                lang.tr("Serial Monitor и прошивка", "Serial Monitor & Flashing"),
                |ui| {
                    setting_row(
                        ui,
                        palette,
                        &needle,
                        lang.tr("Скорость Serial по умолчанию", "Default Serial Baud Rate"),
                        lang.tr(
                            "Используется при подключении к неизвестному порту.",
                            "Used when connecting to an unrecognized serial port.",
                        ),
                        |ui| {
                            egui::ComboBox::from_id_salt("settings_baud")
                                .width(120.0)
                                .selected_text(settings.default_baud.to_string())
                                .show_ui(ui, |ui| {
                                    for &r in STANDARD_BAUD_RATES {
                                        if ui
                                            .selectable_value(&mut settings.default_baud, r, r.to_string())
                                            .clicked()
                                        {
                                            actions.settings_changed = true;
                                        }
                                    }
                                });
                        },
                    );
                    setting_row(
                        ui,
                        palette,
                        &needle,
                        lang.tr(
                            "Авто-возврат Serial после прошивки",
                            "Auto-reconnect Serial after flashing",
                        ),
                        lang.tr(
                            "Временно освобождает COM-порт перед прошивкой и автоматически открывает его снова после успеха.",
                            "Releases COM port during flashing and automatically reconnects when upload succeeds.",
                        ),
                        |ui| {
                            if toggle_switch(
                                ui,
                                &mut settings.auto_reconnect_serial,
                                palette.accent,
                                palette.border,
                            )
                            .changed()
                            {
                                actions.settings_changed = true;
                            }
                        },
                    );
                },
            );
            if state.page == SettingsPage::Hardware {
                show_ssh_card(ui, settings, lang, palette, &needle, actions);
            }
        }
        SettingsPage::RemoteSsh => {
            show_ssh_card(ui, settings, lang, palette, &needle, actions);
        }
        SettingsPage::Plugins => {
            setting_card(
                ui,
                palette,
                lang.tr(
                    "Плагины и точки расширения (VS Code-style)",
                    "Plugins & Contribution Points (VS Code-style)",
                ),
                |ui| {
                    ui.horizontal(|ui| {
                        if icon_button(
                            ui,
                            Icon::Download,
                            palette,
                            false,
                            true,
                            None,
                            lang.tr("Установить плагин (.json)", "Install plugin (.json)"),
                        )
                        .clicked()
                        {
                            actions.install_plugin_json = true;
                        }
                        if icon_button(
                            ui,
                            Icon::Refresh,
                            palette,
                            false,
                            true,
                            None,
                            lang.tr("Перезагрузить плагины и темы", "Reload plugins & themes"),
                        )
                        .clicked()
                        {
                            actions.reload_extensions = true;
                        }
                        ui.separator();
                        ui.add(
                            TextEdit::singleline(&mut state.new_plugin_id)
                                .desired_width(180.0)
                                .hint_text("my-plugin-id"),
                        );
                        if icon_button(
                            ui,
                            Icon::FilePlus,
                            palette,
                            false,
                            true,
                            Some(palette.accent),
                            lang.tr(
                                "Создать заготовку плагина и открыть её JSON",
                                "Scaffold new plugin and open its JSON",
                            ),
                        )
                        .clicked()
                        {
                            let id = state.new_plugin_id.trim().to_string();
                            if !id.is_empty() {
                                actions.scaffold_plugin = Some(id);
                            }
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            lang.tr("Папка плагинов", "Plugins directory"),
                            AppSettings::user_plugins_dir().display()
                        ))
                        .small()
                        .color(palette.text_muted),
                    );
                    ui.separator();

                    for plugin in &extensions.plugins {
                        let m = &plugin.manifest;
                        let mut en = plugin.enabled;
                        setting_row(
                            ui,
                            palette,
                            &needle,
                            &format!("{}  v{}", m.name, m.version),
                            &format!(
                                "{}  |  themes:{} boards:{} cmds:{} snippets:{}",
                                m.description,
                                m.contributes.themes.len(),
                                m.contributes.boards.len(),
                                m.contributes.commands.len(),
                                m.contributes.snippets.len()
                            ),
                            |ui| {
                                if let Some(src) = &plugin.source_path {
                                    if icon_button_sized(
                                        ui,
                                        Icon::File,
                                        26.0,
                                        palette,
                                        false,
                                        true,
                                        None,
                                        lang.tr("Открыть ferro-plugin.json", "Edit ferro-plugin.json"),
                                    )
                                    .clicked()
                                    {
                                        actions.open_file = Some(src.clone());
                                        actions.close = true;
                                    }
                                }
                                if toggle_switch(ui, &mut en, palette.accent, palette.border)
                                    .changed()
                                {
                                    actions.toggle_plugin = Some((m.id.clone(), en));
                                }
                            },
                        );
                    }
                },
            );
        }
        SettingsPage::McpAi => {
            setting_card(
                ui,
                palette,
                lang.tr(
                    "AI / MCP Live Bridge (Model Context Protocol)",
                    "AI / MCP Live Bridge (Model Context Protocol)",
                ),
                |ui| {
                    setting_row(
                        ui,
                        palette,
                        &needle,
                        lang.tr("Включить встроенный MCP-мост", "Enable Built-in MCP Live Bridge"),
                        lang.tr(
                            "Позволяет нейросетям и AI CLI (Antigravity, Claude, Cursor, Codex) видеть код, Serial-вывод, платы и управлять IDE в реальном времени.",
                            "Lets AI agents & CLIs (Antigravity, Claude, Cursor, Codex) see live code, Serial output, boards and control FerroIDE in real time.",
                        ),
                        |ui| {
                            if toggle_switch(
                                ui,
                                &mut settings.mcp_enabled,
                                palette.accent,
                                palette.border,
                            )
                            .changed()
                            {
                                actions.settings_changed = true;
                                actions.restart_mcp_bridge = true;
                            }
                        },
                    );

                    setting_row(
                        ui,
                        palette,
                        &needle,
                        lang.tr("Локальный порт MCP-моста", "Local MCP Bridge Port"),
                        lang.tr(
                            "Адрес http://127.0.0.1:<порт>/mcp и переменная FERRO_MCP_URL во встроенном терминале.",
                            "Endpoint http://127.0.0.1:<port>/mcp and FERRO_MCP_URL in the embedded terminal.",
                        ),
                        |ui| {
                            if icon_button_sized(
                                ui,
                                Icon::Refresh,
                                26.0,
                                palette,
                                false,
                                true,
                                Some(palette.accent),
                                lang.tr("Применить порт и перезапустить мост", "Apply port & restart bridge"),
                            )
                            .clicked()
                            {
                                if let Ok(p) = state.mcp_port_text.trim().parse::<u16>() {
                                    settings.mcp_port = p;
                                    actions.settings_changed = true;
                                    actions.restart_mcp_bridge = true;
                                }
                            }
                            ui.add(
                                TextEdit::singleline(&mut state.mcp_port_text)
                                    .desired_width(80.0),
                            );
                        },
                    );

                    let status_text = if mcp_running {
                        format!(
                            "● ONLINE — http://127.0.0.1:{}/mcp  ({}: {})",
                            settings.mcp_port,
                            lang.tr("запросов", "requests"),
                            mcp_requests
                        )
                    } else {
                        lang.tr("○ Остановлен", "○ Stopped").to_string()
                    };
                    ui.label(
                        RichText::new(status_text)
                            .strong()
                            .color(if mcp_running {
                                Color32::from_rgb(95, 220, 130)
                            } else {
                                palette.text_muted
                            }),
                    );
                    ui.add_space(6.0);

                    let ferro_cli = std::env::current_exe()
                        .ok()
                        .and_then(|p| p.parent().map(|d| d.join("ferro.exe")))
                        .filter(|p| p.is_file())
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "ferro".to_string());
                    let mut cfg = generate_mcp_client_config(&ferro_cli, settings.mcp_port);

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(lang.tr(
                                "Конфиг для подключения любой нейросети / CLI:",
                                "Config snippet for any AI client / CLI:",
                            ))
                            .small()
                            .color(palette.text_muted),
                        );
                        if icon_button_sized(
                            ui,
                            Icon::Copy,
                            26.0,
                            palette,
                            false,
                            true,
                            Some(palette.accent),
                            lang.tr("Скопировать MCP JSON в буфер", "Copy MCP JSON to clipboard"),
                        )
                        .clicked()
                        {
                            actions.copy_mcp_config = true;
                        }
                    });

                    ui.add(
                        TextEdit::multiline(&mut cfg)
                            .font(FontId::monospace(12.0))
                            .desired_rows(9)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                },
            );
        }
        SettingsPage::About => {
            setting_card(ui, palette, "FerroIDE v1.0.0", |ui| {
                ui.label(
                    RichText::new(lang.tr(
                        "Быстрая нативная Embedded IDE на Rust (egui/eframe) для Arduino, Raspberry Pi, ESP32 и STM32 — с поддержкой Rust и C++, плагинами, темами и встроенным MCP-сервером для ИИ.",
                        "Fast native Embedded IDE in Rust (egui/eframe) for Arduino, Raspberry Pi, ESP32, and STM32 — with Rust & C++ support, VS Code-style plugins/themes, and built-in AI MCP server.",
                    )),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "{}: {}",
                        lang.tr("Конфиг", "Config"),
                        AppSettings::settings_path().display()
                    ))
                    .small()
                    .color(palette.text_muted),
                );
            });
        }
    }
}

fn show_themes_card(
    ui: &mut Ui,
    settings: &AppSettings,
    extensions: &ExtensionRegistry,
    lang: UiLanguage,
    palette: &UiPalette,
    needle: &str,
    actions: &mut SettingsActions,
) {
    setting_card(
        ui,
        palette,
        lang.tr("Цветовые темы", "Color Themes"),
        |ui| {
            setting_row(
                ui,
                palette,
                needle,
                lang.tr("Активная тема", "Active Theme"),
                lang.tr(
                    "Мгновенно меняет цвета интерфейса и подсветки кода Rust / C++.",
                    "Instantly updates UI palette and Rust / C++ syntax highlighting.",
                ),
                |ui| {
                    if icon_button_sized(
                        ui,
                        Icon::Download,
                        26.0,
                        palette,
                        false,
                        true,
                        None,
                        lang.tr("Импорт темы (.json)", "Import custom theme (.json)"),
                    )
                    .clicked()
                    {
                        actions.import_theme_json = true;
                    }
                    let active_name = extensions
                        .themes
                        .iter()
                        .find(|t| t.id == settings.active_theme_id)
                        .map(|t| t.name.clone())
                        .unwrap_or_else(|| settings.active_theme_id.clone());
                    egui::ComboBox::from_id_salt("settings_theme_combo")
                        .width(190.0)
                        .selected_text(active_name)
                        .show_ui(ui, |ui| {
                            for t in &extensions.themes {
                                if ui
                                    .selectable_label(settings.active_theme_id == t.id, &t.name)
                                    .clicked()
                                {
                                    actions.apply_theme = Some(t.id.clone());
                                }
                            }
                        });
                },
            );
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    lang.tr("Папка тем", "Themes dir"),
                    AppSettings::user_themes_dir().display()
                ))
                .small()
                .color(palette.text_muted),
            );
        },
    );
}

fn show_lsp_card(
    ui: &mut Ui,
    settings: &mut AppSettings,
    lang: UiLanguage,
    palette: &UiPalette,
    needle: &str,
    actions: &mut SettingsActions,
) {
    setting_card(
        ui,
        palette,
        lang.tr("LSP и анализ кода", "LSP & Code Intelligence"),
        |ui| {
            setting_row(
                ui,
                palette,
                needle,
                lang.tr("Включить LSP (rust-analyzer / clangd)", "Enable LSP (rust-analyzer / clangd)"),
                lang.tr(
                    "Автодополнение по Ctrl+Space и живые диагностики ошибок без перезапуска.",
                    "Autocomplete via Ctrl+Space and live inline diagnostics.",
                ),
                |ui| {
                    if toggle_switch(ui, &mut settings.lsp_enabled, palette.accent, palette.border)
                        .changed()
                    {
                        actions.settings_changed = true;
                    }
                },
            );
        },
    );
}

fn show_ssh_card(
    ui: &mut Ui,
    settings: &mut AppSettings,
    lang: UiLanguage,
    palette: &UiPalette,
    needle: &str,
    actions: &mut SettingsActions,
) {
    if settings.ssh_profiles.is_empty() {
        settings.ssh_profiles.push(Default::default());
    }
    let idx = settings
        .active_ssh_profile
        .min(settings.ssh_profiles.len() - 1);
    let prof = &mut settings.ssh_profiles[idx];

    setting_card(
        ui,
        palette,
        lang.tr("Профиль Raspberry Pi (SSH / SCP)", "Raspberry Pi Profile (SSH / SCP)"),
        |ui| {
            setting_row(ui, palette, needle, "Host / IP", "raspberrypi.local / 192.168.x.x", |ui| {
                if ui.add(TextEdit::singleline(&mut prof.host).desired_width(210.0)).changed() {
                    actions.settings_changed = true;
                }
            });
            setting_row(ui, palette, needle, "Username", "pi / ubuntu / root", |ui| {
                if ui.add(TextEdit::singleline(&mut prof.username).desired_width(210.0)).changed() {
                    actions.settings_changed = true;
                }
            });
            setting_row(
                ui,
                palette,
                needle,
                lang.tr("Удалённая папка", "Remote directory"),
                "/home/pi/ferro-app",
                |ui| {
                    if ui
                        .add(TextEdit::singleline(&mut prof.remote_dir).desired_width(210.0))
                        .changed()
                    {
                        actions.settings_changed = true;
                    }
                },
            );
            setting_row(
                ui,
                palette,
                needle,
                lang.tr("Запускать после загрузки", "Run binary after upload"),
                lang.tr(
                    "Автоматически компилировать и запускать бинарник на Raspberry Pi.",
                    "Automatically build and run the binary on Raspberry Pi over SSH.",
                ),
                |ui| {
                    if toggle_switch(
                        ui,
                        &mut prof.run_after_upload,
                        palette.accent,
                        palette.border,
                    )
                    .changed()
                    {
                        actions.settings_changed = true;
                    }
                },
            );
        },
    );
}
