use crate::icons::{icon_button_sized, toggle_switch, Icon};
use crate::theme_ui::UiPalette;
use egui::{
    Align, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    TextEdit, Ui, Vec2,
};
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
    let forced_expand = screen.width() < 1040.0 || screen.height() < 620.0;
    let expanded = settings.settings_expanded || forced_expand;

    // Dimmed backdrop behind floating card
    if !expanded {
        egui::Area::new(egui::Id::new("settings_backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Middle)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 150));
                if resp.clicked() {
                    actions.close = true;
                }
            });
    }

    let card_rect = if expanded {
        Rect::from_min_max(Pos2::new(screen.left(), screen.top() + 42.0), screen.max)
    } else {
        let size = Vec2::new(
            (screen.width() - 120.0).clamp(840.0, 1140.0),
            (screen.height() - 110.0).clamp(520.0, 740.0),
        );
        Rect::from_center_size(screen.center(), size)
    };

    let rounding = if expanded {
        CornerRadius::ZERO
    } else {
        CornerRadius::same(10)
    };

    let header_h = 48.0_f32;
    let tree_w = 248.0_f32;
    let body_h = (card_rect.height() - header_h - 1.0).max(200.0);
    let right_w = (card_rect.width() - tree_w - 1.0).max(320.0);

    egui::Area::new(egui::Id::new("settings_surface"))
        .fixed_pos(card_rect.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            // Paint card background & shadow cleanly across exact card_rect
            let painter = ui.painter();
            if !expanded {
                let shadow = egui::Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 2,
                    color: Color32::from_black_alpha(135),
                };
                painter.add(shadow.as_shape(card_rect, rounding));
            }
            painter.rect_filled(card_rect, rounding, palette.bg_window);

            // Header background
            let header_rect = Rect::from_min_size(card_rect.min, Vec2::new(card_rect.width(), header_h));
            painter.rect_filled(
                header_rect,
                CornerRadius {
                    nw: rounding.nw,
                    ne: rounding.ne,
                    sw: 0,
                    se: 0,
                },
                palette.bg_toolbar,
            );
            // Left tree column background
            let tree_rect = Rect::from_min_size(
                Pos2::new(card_rect.left(), card_rect.top() + header_h + 1.0),
                Vec2::new(tree_w, body_h),
            );
            painter.rect_filled(
                tree_rect,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: rounding.sw,
                    se: 0,
                },
                palette.bg_panel,
            );

            // Crisp divider lines
            painter.line_segment(
                [
                    Pos2::new(card_rect.left(), card_rect.top() + header_h),
                    Pos2::new(card_rect.right(), card_rect.top() + header_h),
                ],
                Stroke::new(1.0_f32, palette.border),
            );
            painter.line_segment(
                [
                    Pos2::new(card_rect.left() + tree_w, card_rect.top() + header_h),
                    Pos2::new(card_rect.left() + tree_w, card_rect.bottom()),
                ],
                Stroke::new(1.0_f32, palette.border),
            );

            // Outer border
            painter.rect_stroke(
                card_rect,
                rounding,
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );

            // 1. Header UI (strictly bounded to header_rect)
            let mut header_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(header_rect.shrink2(Vec2::new(12.0, 6.0)))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            header_ui.spacing_mut().item_spacing.x = 8.0;
            if icon_button_sized(
                &mut header_ui,
                Icon::Back,
                28.0,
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
            header_ui.label(
                RichText::new(lang.tr("Настройки", "Settings"))
                    .strong()
                    .size(15.5),
            );
            header_ui.add_space(16.0);
            let search_resp = header_ui.add(
                TextEdit::singleline(&mut state.search)
                    .desired_width(280.0)
                    .hint_text(lang.tr("Поиск по параметрам...", "Search settings...")),
            );
            if !state.search.is_empty()
                && icon_button_sized(
                    &mut header_ui,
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
                search_resp.request_focus();
            }

            header_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button_sized(
                    ui,
                    Icon::Close,
                    28.0,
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
                    if icon_button_sized(ui, exp_icon, 28.0, palette, false, true, None, tip)
                        .clicked()
                    {
                        settings.settings_expanded = !settings.settings_expanded;
                        actions.settings_changed = true;
                    }
                }
            });

            // 2. Left SectionTree UI (explicit TOP_DOWN layout inside tree_rect!)
            let mut tree_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(tree_rect.shrink2(Vec2::new(10.0, 10.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            tree_ui.spacing_mut().item_spacing.y = 2.0;
            show_section_tree(&mut tree_ui, state, lang, palette);

            // 3. Right Page UI (explicit TOP_DOWN layout inside page_rect!)
            let page_rect = Rect::from_min_size(
                Pos2::new(card_rect.left() + tree_w + 1.0, card_rect.top() + header_h + 1.0),
                Vec2::new(right_w, body_h),
            );
            let mut page_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(page_rect.shrink2(Vec2::new(24.0, 16.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            ScrollArea::vertical()
                .id_salt("settings_page_scroll")
                .auto_shrink([false, false])
                .show(&mut page_ui, |ui| {
                    ui.set_max_width(780.0);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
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
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let row_w = ui.available_width();
            for meta in PAGES {
                let hits = match_count(meta, &needle);
                let dimmed = !needle.is_empty() && hits == 0;
                let selected = state.page == meta.page;

                let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 34.0), Sense::click());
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

                    let indent = if meta.is_child { 28.0 } else { 14.0 };
                    let text_color = if selected {
                        palette.text_primary
                    } else if dimmed {
                        palette.text_muted.gamma_multiply(0.45)
                    } else if meta.is_child {
                        palette.text_primary.gamma_multiply(0.84)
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
    ui.vertical(|ui| {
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
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    add_contents(ui);
                });
            });
        ui.add_space(16.0);
    });
}

fn setting_row(
    ui: &mut Ui,
    palette: &UiPalette,
    needle: &str,
    title: &str,
    description: &str,
    show_divider: bool,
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
            .inner_margin(egui::Margin::symmetric(6, 6))
    } else {
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(2, 6))
    };

    frame.show(ui, |ui| {
        let total_w = ui.available_width();
        let text_w = (total_w - 230.0).max(180.0);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(text_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.label(RichText::new(title).strong().size(13.5));
                    if !description.is_empty() {
                        ui.label(
                            RichText::new(description)
                                .size(12.0)
                                .color(palette.text_muted),
                        );
                    }
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                control(ui);
            });
        });
    });

    if show_divider {
        ui.separator();
    }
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
                        false,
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
                        false,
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
                        true,
                        |ui| {
                            egui::ComboBox::from_id_salt("settings_baud")
                                .width(120.0)
                                .selected_text(settings.default_baud.to_string())
                                .show_ui(ui, |ui| {
                                    for &r in STANDARD_BAUD_RATES {
                                        if ui
                                            .selectable_value(
                                                &mut settings.default_baud,
                                                r,
                                                r.to_string(),
                                            )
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
                            "Временно освобождает COM-порт перед прошивкой и открывает снова после успеха.",
                            "Releases COM port during flashing and reconnects automatically on success.",
                        ),
                        false,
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
                        if icon_button_sized(
                            ui,
                            Icon::Download,
                            28.0,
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
                        if icon_button_sized(
                            ui,
                            Icon::Refresh,
                            28.0,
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
                                .desired_width(190.0)
                                .hint_text("my-plugin-id"),
                        );
                        if icon_button_sized(
                            ui,
                            Icon::FilePlus,
                            28.0,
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
                    ui.add_space(4.0);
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

                    let total = extensions.plugins.len();
                    for (idx, plugin) in extensions.plugins.iter().enumerate() {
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
                            idx + 1 < total,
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
                        true,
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
                        true,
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
                                TextEdit::singleline(&mut state.mcp_port_text).desired_width(80.0),
                            );
                        },
                    );

                    ui.add_space(4.0);
                    let status_text = if mcp_running {
                        format!(
                            "ONLINE — http://127.0.0.1:{}/mcp  ({}: {})",
                            settings.mcp_port,
                            lang.tr("запросов", "requests"),
                            mcp_requests
                        )
                    } else {
                        lang.tr("Остановлен", "Stopped").to_string()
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
                    ui.add_space(4.0);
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
                ui.label(RichText::new(lang.tr(
                    "Быстрая нативная Embedded IDE на Rust (egui/eframe) для Arduino, Raspberry Pi, ESP32 и STM32 — с поддержкой Rust и C++, плагинами, темами и встроенным MCP-сервером для ИИ.",
                    "Fast native Embedded IDE in Rust (egui/eframe) for Arduino, Raspberry Pi, ESP32, and STM32 — with Rust & C++ support, VS Code-style plugins/themes, and built-in AI MCP server.",
                )));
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
                false,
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
            ui.add_space(4.0);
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
                false,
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
            setting_row(ui, palette, needle, "Host / IP", "raspberrypi.local / 192.168.x.x", true, |ui| {
                if ui.add(TextEdit::singleline(&mut prof.host).desired_width(210.0)).changed() {
                    actions.settings_changed = true;
                }
            });
            setting_row(ui, palette, needle, "Username", "pi / ubuntu / root", true, |ui| {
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
                true,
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
                false,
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
