use crate::editor_ops::capture_pressed_chord;
use crate::icons::{icon_button_sized, toggle_switch, Icon};
use crate::theme_ui::UiPalette;
use egui::{
    Align, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    TextEdit, Ui, Vec2,
};
use ferro_core::serial::STANDARD_BAUD_RATES;
use ferro_core::{
    generate_mcp_client_config, ActionId, AppSettings, ExtensionRegistry, LanguagePreference,
    UiLanguage,
};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    General,
    LanguageUi,
    Themes,
    Panels,
    Editor,
    Hotkeys,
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
        keywords: "общие general язык language тема theme интерфейс ui настройки settings панели panels",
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
        page: SettingsPage::Panels,
        ru: "Панели и элементы",
        en: "Panels & Visibility",
        is_child: true,
        keywords: "панели panels левая нижняя sidebar dock видимость visibility скрыть показать hide show serial терминал terminal плоттер plotter распиновка pinout библиотеки libraries платы boards",
    },
    PageMeta {
        page: SettingsPage::Editor,
        ru: "Редактор",
        en: "Editor",
        is_child: false,
        keywords: "редактор editor шрифт font размер size подсветка syntax клавиши hotkeys",
    },
    PageMeta {
        page: SettingsPage::Hotkeys,
        ru: "Горячие клавиши",
        en: "Keybindings",
        is_child: true,
        keywords: "горячие клавиши hotkeys keybindings shortcuts f11 fullscreen ctrl alt переместить строку дублировать поиск найти find replace",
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
    /// User clicked Apply or Save — commit the entire draft into live settings and persist to disk.
    pub commit_draft: Option<AppSettings>,
    pub reload_extensions: bool,
    pub import_theme_json: bool,
    pub install_plugin_json: bool,
    pub scaffold_plugin: Option<String>,
    pub open_file: Option<PathBuf>,
    pub copy_mcp_config: bool,
}

impl Default for SettingsActions {
    fn default() -> Self {
        Self {
            close: false,
            commit_draft: None,
            reload_extensions: false,
            import_theme_json: false,
            install_plugin_json: false,
            scaffold_plugin: None,
            open_file: None,
            copy_mcp_config: false,
        }
    }
}

pub struct SettingsDialogState {
    pub open: bool,
    pub page: SettingsPage,
    pub search: String,
    pub new_plugin_id: String,
    pub mcp_port_text: String,
    pub recording_hotkey: Option<ActionId>,
    /// Pending draft edited during a settings visit (`dpxrs-ws` model: nothing commits until Apply/Save).
    pub draft: AppSettings,
}

impl SettingsDialogState {
    pub fn new(current: &AppSettings) -> Self {
        Self {
            open: false,
            page: SettingsPage::LanguageUi,
            search: String::new(),
            new_plugin_id: "my-ferro-plugin".to_string(),
            mcp_port_text: current.mcp_port.to_string(),
            recording_hotkey: None,
            draft: current.clone(),
        }
    }

    pub fn open_with(&mut self, current: &AppSettings, page: Option<SettingsPage>) {
        if !self.open {
            self.draft = current.clone();
            self.mcp_port_text = current.mcp_port.to_string();
        }
        if let Some(p) = page {
            self.page = p;
        }
        self.open = true;
    }

    pub fn toggle_with(&mut self, current: &AppSettings) {
        if self.open {
            self.open = false;
        } else {
            self.open_with(current, None);
        }
    }

    pub fn sync_port_into_draft(&mut self) {
        if let Ok(p) = self.mcp_port_text.trim().parse::<u16>() {
            if p >= 1024 {
                self.draft.mcp_port = p;
            }
        }
    }

    pub fn is_dirty(&self, live: &AppSettings) -> bool {
        self.draft != *live
    }
}

fn page_has_edits(page: SettingsPage, draft: &AppSettings, live: &AppSettings) -> bool {
    match page {
        SettingsPage::General => {
            draft.language_pref != live.language_pref
                || draft.active_theme_id != live.active_theme_id
                || draft.panels != live.panels
        }
        SettingsPage::LanguageUi => draft.language_pref != live.language_pref,
        SettingsPage::Themes => draft.active_theme_id != live.active_theme_id,
        SettingsPage::Panels => draft.panels != live.panels,
        SettingsPage::Editor => {
            (draft.editor_font_size - live.editor_font_size).abs() > f32::EPSILON
                || draft.lsp_enabled != live.lsp_enabled
                || draft.keybindings != live.keybindings
        }
        SettingsPage::Hotkeys => draft.keybindings != live.keybindings,
        SettingsPage::Lsp => draft.lsp_enabled != live.lsp_enabled,
        SettingsPage::Hardware => {
            draft.default_baud != live.default_baud
                || draft.auto_reconnect_serial != live.auto_reconnect_serial
                || draft.ssh_profiles != live.ssh_profiles
        }
        SettingsPage::SerialPlotter => {
            draft.default_baud != live.default_baud
                || draft.auto_reconnect_serial != live.auto_reconnect_serial
        }
        SettingsPage::RemoteSsh => draft.ssh_profiles != live.ssh_profiles,
        SettingsPage::Plugins => draft.disabled_plugins != live.disabled_plugins,
        SettingsPage::McpAi => {
            draft.mcp_enabled != live.mcp_enabled || draft.mcp_port != live.mcp_port
        }
        SettingsPage::About => false,
    }
}

/// Renders the `dpxrs-ws`-style Settings view with:
/// - Floating card OR full-window expanded mode
/// - Left 2-level searchable SectionTree with match-count capsules & edited dots
/// - Right SettingCards & SettingRows
/// - Bottom Apply / Save / Cancel action bar (pending draft until committed!)
#[allow(clippy::too_many_arguments)]
pub fn show_settings_view(
    ctx: &egui::Context,
    state: &mut SettingsDialogState,
    live_settings: &AppSettings,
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

    state.sync_port_into_draft();
    let dirty = state.is_dirty(live_settings);

    let screen = ctx.screen_rect();
    let forced_expand = screen.width() < 1040.0 || screen.height() < 620.0;
    let expanded = state.draft.settings_expanded || forced_expand;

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
            (screen.height() - 100.0).clamp(540.0, 760.0),
        );
        Rect::from_center_size(screen.center(), size)
    };

    let rounding = if expanded {
        CornerRadius::ZERO
    } else {
        CornerRadius::same(10)
    };

    let header_h = 48.0_f32;
    let footer_h = 50.0_f32;
    let tree_w = 248.0_f32;
    let body_h = (card_rect.height() - header_h - footer_h - 2.0).max(180.0);
    let right_w = (card_rect.width() - tree_w - 1.0).max(320.0);

    egui::Area::new(egui::Id::new("settings_surface"))
        .fixed_pos(card_rect.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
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

            // Header bar background
            let header_rect =
                Rect::from_min_size(card_rect.min, Vec2::new(card_rect.width(), header_h));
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

            // Footer bar background
            let footer_rect = Rect::from_min_size(
                Pos2::new(card_rect.left(), card_rect.bottom() - footer_h),
                Vec2::new(card_rect.width(), footer_h),
            );
            painter.rect_filled(
                footer_rect,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: rounding.sw,
                    se: rounding.se,
                },
                palette.bg_toolbar,
            );

            // Left tree column background
            let tree_rect = Rect::from_min_size(
                Pos2::new(card_rect.left(), card_rect.top() + header_h + 1.0),
                Vec2::new(tree_w, body_h),
            );
            painter.rect_filled(tree_rect, CornerRadius::ZERO, palette.bg_panel);

            // Dividers
            painter.line_segment(
                [
                    Pos2::new(card_rect.left(), card_rect.top() + header_h),
                    Pos2::new(card_rect.right(), card_rect.top() + header_h),
                ],
                Stroke::new(1.0_f32, palette.border),
            );
            painter.line_segment(
                [
                    Pos2::new(card_rect.left(), footer_rect.top()),
                    Pos2::new(card_rect.right(), footer_rect.top()),
                ],
                Stroke::new(1.0_f32, palette.border),
            );
            painter.line_segment(
                [
                    Pos2::new(card_rect.left() + tree_w, card_rect.top() + header_h),
                    Pos2::new(card_rect.left() + tree_w, footer_rect.top()),
                ],
                Stroke::new(1.0_f32, palette.border),
            );
            painter.rect_stroke(
                card_rect,
                rounding,
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );

            // 1. Header UI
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
                    lang.tr("Закрыть без сохранения", "Close without saving"),
                )
                .clicked()
                {
                    actions.close = true;
                }
                if !forced_expand {
                    let exp_icon = if state.draft.settings_expanded {
                        Icon::Collapse
                    } else {
                        Icon::Expand
                    };
                    let tip = if state.draft.settings_expanded {
                        lang.tr("Свернуть в карточку", "Restore floating card")
                    } else {
                        lang.tr("Развернуть на всё окно", "Expand to full window")
                    };
                    if icon_button_sized(ui, exp_icon, 28.0, palette, false, true, None, tip)
                        .clicked()
                    {
                        state.draft.settings_expanded = !state.draft.settings_expanded;
                    }
                }
            });

            // 2. Left SectionTree UI
            let mut tree_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(tree_rect.shrink2(Vec2::new(10.0, 10.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            tree_ui.spacing_mut().item_spacing.y = 2.0;
            show_section_tree(&mut tree_ui, state, live_settings, lang, palette);

            // 3. Right Page UI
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
                        extensions,
                        lang,
                        palette,
                        mcp_running,
                        mcp_requests,
                        &mut actions,
                    );
                });

            // 4. Bottom Action Footer (dpxrs-ws style: Reset | Cancel | Apply | Save)
            let mut footer_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(footer_rect.shrink2(Vec2::new(16.0, 8.0)))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if dirty {
                let (dot_rect, _) =
                    footer_ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                footer_ui
                    .painter()
                    .circle_filled(dot_rect.center(), 3.5, palette.accent);
                footer_ui.label(
                    RichText::new(lang.tr(
                        "Есть несохранённые изменения",
                        "Unsaved changes",
                    ))
                    .small()
                    .color(palette.accent),
                );
                footer_ui.add_space(8.0);
                if footer_ui
                    .button(lang.tr("Сбросить", "Reset"))
                    .clicked()
                {
                    state.draft = live_settings.clone();
                    state.mcp_port_text = live_settings.mcp_port.to_string();
                }
            } else {
                footer_ui.label(
                    RichText::new(lang.tr(
                        "Все изменения применены",
                        "All changes saved",
                    ))
                    .small()
                    .color(palette.text_muted),
                );
            }

            footer_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                // Primary Save button (Apply + Save + Close)
                let save_btn = egui::Button::new(
                    RichText::new(lang.tr("Сохранить", "Save"))
                        .strong()
                        .color(Color32::from_rgb(16, 18, 22)),
                )
                .fill(palette.accent)
                .min_size(Vec2::new(96.0, 30.0));
                if ui.add(save_btn).clicked() {
                    actions.commit_draft = Some(state.draft.clone());
                    actions.close = true;
                }

                // Apply button (Apply + Save, stay in Settings)
                let apply_btn = egui::Button::new(lang.tr("Применить", "Apply"))
                    .min_size(Vec2::new(92.0, 30.0));
                if ui.add_enabled(dirty, apply_btn).clicked() {
                    actions.commit_draft = Some(state.draft.clone());
                }

                // Cancel button (Discard draft & close)
                let cancel_btn = egui::Button::new(lang.tr("Отмена", "Cancel"))
                    .min_size(Vec2::new(82.0, 30.0));
                if ui.add(cancel_btn).clicked() {
                    state.draft = live_settings.clone();
                    actions.close = true;
                }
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
    live_settings: &AppSettings,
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
                let edited = page_has_edits(meta.page, &state.draft, live_settings);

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

                    // Match count capsule OR `dpxrs-ws` edited dot!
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
                    } else if edited {
                        ui.painter().circle_filled(
                            Pos2::new(rect.right() - 14.0, rect.center().y),
                            3.5,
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
                                .selected_text(state.draft.language_pref.label(lang))
                                .show_ui(ui, |ui| {
                                    for pref in [
                                        LanguagePreference::Auto,
                                        LanguagePreference::Ru,
                                        LanguagePreference::En,
                                    ] {
                                        if ui
                                            .selectable_label(
                                                state.draft.language_pref == pref,
                                                pref.label(lang),
                                            )
                                            .clicked()
                                        {
                                            state.draft.language_pref = pref;
                                        }
                                    }
                                });
                        },
                    );
                },
            );

            if state.page == SettingsPage::General {
                show_themes_card(ui, &mut state.draft, extensions, lang, palette, &needle, actions);
                show_panels_cards(ui, &mut state.draft, lang, palette, &needle);
            }
        }
        SettingsPage::Themes => {
            show_themes_card(ui, &mut state.draft, extensions, lang, palette, &needle, actions);
        }
        SettingsPage::Panels => {
            show_panels_cards(ui, &mut state.draft, lang, palette, &needle);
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
                            ui.add(egui::Slider::new(
                                &mut state.draft.editor_font_size,
                                10.0..=24.0,
                            ));
                        },
                    );
                },
            );
            show_lsp_card(ui, &mut state.draft, lang, palette, &needle);
        }
        SettingsPage::Hotkeys => {
            show_hotkeys_card(ui, state, lang, palette, &needle);
        }
        SettingsPage::Lsp => {
            show_lsp_card(ui, &mut state.draft, lang, palette, &needle);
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
                                .selected_text(state.draft.default_baud.to_string())
                                .show_ui(ui, |ui| {
                                    for &r in STANDARD_BAUD_RATES {
                                        ui.selectable_value(
                                            &mut state.draft.default_baud,
                                            r,
                                            r.to_string(),
                                        );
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
                            toggle_switch(
                                ui,
                                &mut state.draft.auto_reconnect_serial,
                                palette.accent,
                                palette.border,
                            );
                        },
                    );
                },
            );
            if state.page == SettingsPage::Hardware {
                show_ssh_card(ui, &mut state.draft, lang, palette, &needle);
            }
        }
        SettingsPage::RemoteSsh => {
            show_ssh_card(ui, &mut state.draft, lang, palette, &needle);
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
                        let mut en = state.draft.is_plugin_enabled(&m.id);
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
                                    state.draft.set_plugin_enabled(&m.id, en);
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
                            toggle_switch(
                                ui,
                                &mut state.draft.mcp_enabled,
                                palette.accent,
                                palette.border,
                            );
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
                            ui.add(
                                TextEdit::singleline(&mut state.mcp_port_text).desired_width(86.0),
                            );
                        },
                    );

                    ui.add_space(4.0);
                    let status_text = if mcp_running {
                        format!(
                            "ONLINE — http://127.0.0.1:{}/mcp  ({}: {})",
                            state.draft.mcp_port,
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
                    let mut cfg = generate_mcp_client_config(&ferro_cli, state.draft.mcp_port);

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

fn show_panels_cards(
    ui: &mut Ui,
    draft: &mut AppSettings,
    lang: UiLanguage,
    palette: &UiPalette,
    needle: &str,
) {
    ui.label(
        RichText::new(lang.tr(
            "Скрытые элементы исчезают с панелей, но их всегда можно открыть через поиск (Ctrl+Shift+P) — они временно появятся на своём месте до переключения на другую вкладку.",
            "Hidden items are removed from the bars, but can still be opened anytime via Search (Ctrl+Shift+P) — they appear temporarily in place until you switch to another tab.",
        ))
        .small()
        .color(palette.text_muted),
    );
    ui.add_space(10.0);

    setting_card(
        ui,
        palette,
        lang.tr("Левая панель (Activity Rail)", "Left Panel (Activity Rail)"),
        |ui| {
            let p = &mut draft.panels;
            setting_row(ui, palette, needle, lang.tr("Подключённые платы", "Connected Devices"), lang.tr("Автопоиск COM-портов и UF2-дисков", "Auto-detect COM ports & UF2 drives"), true, |ui| {
                toggle_switch(ui, &mut p.rail_devices, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Файлы проекта", "Project Explorer"), lang.tr("Дерево файлов и шаблоны", "File tree & templates"), true, |ui| {
                toggle_switch(ui, &mut p.rail_files, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Менеджер библиотек", "Library Manager"), lang.tr("Библиотеки C++ (Arduino) и крейты Rust", "C++ Arduino libraries & Rust crates"), true, |ui| {
                toggle_switch(ui, &mut p.rail_libraries, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Тулчейны", "Toolchains"), lang.tr("rustc, cargo, arduino-cli, avrdude, таргеты", "rustc, cargo, arduino-cli, avrdude, targets"), true, |ui| {
                toggle_switch(ui, &mut p.rail_toolchains, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Плагины и сниппеты", "Plugins & Snippets"), lang.tr("Команды расширений и фрагменты кода", "Extension commands & snippets"), true, |ui| {
                toggle_switch(ui, &mut p.rail_extensions, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Raspberry Pi SSH / Debug", "Raspberry Pi SSH / Debug"), lang.tr("Удалённый деплой и SWD probe-rs RTT", "Remote SSH deploy & SWD probe-rs RTT"), false, |ui| {
                toggle_switch(ui, &mut p.rail_remote_debug, palette.accent, palette.border);
            });
        },
    );

    setting_card(
        ui,
        palette,
        lang.tr("Нижняя панель (Dock)", "Bottom Panel (Dock)"),
        |ui| {
            let p = &mut draft.panels;
            setting_row(ui, palette, needle, "Serial Monitor", lang.tr("Консоль COM-порта", "Live COM port console"), true, |ui| {
                toggle_switch(ui, &mut p.dock_serial, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Терминал / AI CLI", "Terminal / AI CLI"), lang.tr("Встроенная оболочка с FERRO_MCP_URL", "Embedded shell with FERRO_MCP_URL"), true, |ui| {
                toggle_switch(ui, &mut p.dock_terminal, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, "Serial Plotter", lang.tr("Графики данных с датчиков", "Real-time sensor waveform plotter"), true, |ui| {
                toggle_switch(ui, &mut p.dock_plotter, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Проблемы и ошибки", "Problems & Diagnostics"), lang.tr("Кликабельные ошибки компилятора и LSP", "Clickable compiler & LSP errors"), true, |ui| {
                toggle_switch(ui, &mut p.dock_problems, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Вывод сборки", "Build & Flash Output"), lang.tr("Логи arduino-cli, cargo, avrdude, UF2", "Build & flash process logs"), true, |ui| {
                toggle_switch(ui, &mut p.dock_build_log, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Распиновка плат", "Pinout Viewer"), lang.tr("Схемы Arduino Uno/Nano, Pico и RPi 40-pin", "Arduino Uno/Nano, Pico & RPi 40-pin diagrams"), true, |ui| {
                toggle_switch(ui, &mut p.dock_pinout, palette.accent, palette.border);
            });
            setting_row(ui, palette, needle, lang.tr("Каталог плат", "Boards Catalog"), lang.tr("Таблица поддерживаемых контроллеров", "Supported microcontrollers catalog"), false, |ui| {
                toggle_switch(ui, &mut p.dock_boards, palette.accent, palette.border);
            });
        },
    );
}

fn show_themes_card(
    ui: &mut Ui,
    draft: &mut AppSettings,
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
                    "Мгновенно меняет цвета интерфейса и подсветки кода Rust / C++ после нажатия «Применить» или «Сохранить».",
                    "Updates UI palette and Rust / C++ syntax highlighting when you click Apply or Save.",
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
                        .find(|t| t.id == draft.active_theme_id)
                        .map(|t| t.name.clone())
                        .unwrap_or_else(|| draft.active_theme_id.clone());
                    egui::ComboBox::from_id_salt("settings_theme_combo")
                        .width(190.0)
                        .selected_text(active_name)
                        .show_ui(ui, |ui| {
                            for t in &extensions.themes {
                                if ui
                                    .selectable_label(draft.active_theme_id == t.id, &t.name)
                                    .clicked()
                                {
                                    draft.active_theme_id = t.id.clone();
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

fn show_hotkeys_card(
    ui: &mut Ui,
    state: &mut SettingsDialogState,
    lang: UiLanguage,
    palette: &UiPalette,
    needle: &str,
) {
    // Capture key chord if recording is active
    if let Some(target_action) = state.recording_hotkey {
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if esc {
            state.recording_hotkey = None;
        } else if let Some(chord) = ui.input(capture_pressed_chord) {
            state.draft.keybindings.set(target_action, chord);
            state.recording_hotkey = None;
        }
    }

    setting_card(
        ui,
        palette,
        lang.tr(
            "Горячие клавиши (нажмите на комбинацию для переназначения)",
            "Keybindings (click a shortcut to record a new key combination)",
        ),
        |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(lang.tr(
                        "Поддерживаются F11 (полный экран), перестановка строк, дублирование, комментарии, поиск/замена и др.",
                        "Supports F11 fullscreen, move/duplicate/delete/comment lines, find/replace, and all IDE actions.",
                    ))
                    .small()
                    .color(palette.text_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button(lang.tr("Сбросить все", "Reset all"))
                        .clicked()
                    {
                        state.draft.keybindings.reset_all();
                        state.recording_hotkey = None;
                    }
                });
            });
            ui.separator();

            let all = ActionId::all();
            let total = all.len();
            for (idx, &action) in all.iter().enumerate() {
                let (ru, en) = action.label_ru_en();
                let title = lang.tr(ru, en);
                let chord = state.draft.keybindings.get(action);
                let display = chord.display();
                let is_rec = state.recording_hotkey == Some(action);
                let customized = state.draft.keybindings.is_customized(action);

                setting_row(
                    ui,
                    palette,
                    needle,
                    title,
                    &format!(
                        "{}: {}",
                        lang.tr("По умолчанию", "Default"),
                        action.default_shortcut().display()
                    ),
                    idx + 1 < total,
                    |ui| {
                        if customized
                            && icon_button_sized(
                                ui,
                                Icon::Reset,
                                24.0,
                                palette,
                                false,
                                true,
                                None,
                                lang.tr("Сбросить по умолчанию", "Reset to default"),
                            )
                            .clicked()
                        {
                            state.draft.keybindings.reset(action);
                        }

                        let btn_text = if is_rec {
                            RichText::new(lang.tr("Нажмите клавиши...", "Press keys..."))
                                .strong()
                                .color(Color32::from_rgb(16, 18, 22))
                        } else {
                            RichText::new(&display)
                                .font(FontId::monospace(12.5))
                                .color(if customized {
                                    palette.accent
                                } else {
                                    palette.text_primary
                                })
                        };

                        let btn = egui::Button::new(btn_text)
                            .fill(if is_rec {
                                palette.accent
                            } else {
                                palette.bg_editor
                            })
                            .min_size(Vec2::new(118.0, 26.0));
                        if ui.add(btn).clicked() {
                            state.recording_hotkey = if is_rec { None } else { Some(action) };
                        }
                    },
                );
            }
        },
    );
}

fn show_lsp_card(
    ui: &mut Ui,
    draft: &mut AppSettings,
    lang: UiLanguage,
    palette: &UiPalette,
    needle: &str,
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
                    toggle_switch(ui, &mut draft.lsp_enabled, palette.accent, palette.border);
                },
            );
        },
    );
}

fn show_ssh_card(
    ui: &mut Ui,
    draft: &mut AppSettings,
    lang: UiLanguage,
    palette: &UiPalette,
    needle: &str,
) {
    if draft.ssh_profiles.is_empty() {
        draft.ssh_profiles.push(Default::default());
    }
    let idx = draft
        .active_ssh_profile
        .min(draft.ssh_profiles.len() - 1);
    let prof = &mut draft.ssh_profiles[idx];

    setting_card(
        ui,
        palette,
        lang.tr("Профиль Raspberry Pi (SSH / SCP)", "Raspberry Pi Profile (SSH / SCP)"),
        |ui| {
            setting_row(ui, palette, needle, "Host / IP", "raspberrypi.local / 192.168.x.x", true, |ui| {
                ui.add(TextEdit::singleline(&mut prof.host).desired_width(210.0));
            });
            setting_row(ui, palette, needle, "Username", "pi / ubuntu / root", true, |ui| {
                ui.add(TextEdit::singleline(&mut prof.username).desired_width(210.0));
            });
            setting_row(
                ui,
                palette,
                needle,
                lang.tr("Удалённая папка", "Remote directory"),
                "/home/pi/ferro-app",
                true,
                |ui| {
                    ui.add(TextEdit::singleline(&mut prof.remote_dir).desired_width(210.0));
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
                    toggle_switch(
                        ui,
                        &mut prof.run_after_upload,
                        palette.accent,
                        palette.border,
                    );
                },
            );
        },
    );
}
