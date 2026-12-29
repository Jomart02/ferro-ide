use egui::{Color32, Visuals};
use ferro_core::{parse_hex_rgb, ThemeDefinition};

#[derive(Debug, Clone, Copy)]
pub struct UiPalette {
    pub bg_panel: Color32,
    pub bg_window: Color32,
    pub bg_editor: Color32,
    pub bg_toolbar: Color32,
    pub bg_card: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub syntax: SyntaxPalette,
}

#[derive(Debug, Clone, Copy)]
pub struct SyntaxPalette {
    pub plain: Color32,
    pub keyword: Color32,
    pub ty: Color32,
    pub string: Color32,
    pub comment: Color32,
    pub number: Color32,
    pub macro_or_preproc: Color32,
    pub api: Color32,
}

fn rgb(hex: &str) -> Color32 {
    let [r, g, b] = parse_hex_rgb(hex);
    Color32::from_rgb(r, g, b)
}

impl UiPalette {
    pub fn from_theme(theme: &ThemeDefinition) -> Self {
        let c = &theme.colors;
        Self {
            bg_panel: rgb(&c.bg_panel),
            bg_window: rgb(&c.bg_window),
            bg_editor: rgb(&c.bg_editor),
            bg_toolbar: rgb(&c.bg_toolbar),
            bg_card: rgb(&c.bg_card),
            border: rgb(&c.border),
            accent: rgb(&c.accent),
            selection: rgb(&c.selection),
            text_primary: rgb(&c.text_primary),
            text_muted: rgb(&c.text_muted),
            syntax: SyntaxPalette {
                plain: rgb(&c.syntax_plain),
                keyword: rgb(&c.syntax_keyword),
                ty: rgb(&c.syntax_type),
                string: rgb(&c.syntax_string),
                comment: rgb(&c.syntax_comment),
                number: rgb(&c.syntax_number),
                macro_or_preproc: rgb(&c.syntax_macro),
                api: rgb(&c.syntax_api),
            },
        }
    }

    pub fn apply_to_ctx(&self, ctx: &egui::Context, is_light: bool) {
        let mut visuals = if is_light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        visuals.panel_fill = self.bg_panel;
        visuals.window_fill = self.bg_window;
        visuals.extreme_bg_color = self.bg_editor;
        visuals.selection.bg_fill = self.selection;
        visuals.override_text_color = Some(self.text_primary);
        ctx.set_visuals(visuals);
    }
}
