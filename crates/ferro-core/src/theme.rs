use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeColors {
    pub bg_panel: String,
    pub bg_window: String,
    pub bg_editor: String,
    pub bg_toolbar: String,
    pub bg_card: String,
    pub border: String,
    pub accent: String,
    pub selection: String,
    pub text_primary: String,
    pub text_muted: String,
    // Syntax tokens
    pub syntax_plain: String,
    pub syntax_keyword: String,
    pub syntax_type: String,
    pub syntax_string: String,
    pub syntax_comment: String,
    pub syntax_number: String,
    pub syntax_macro: String,
    pub syntax_api: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeDefinition {
    pub id: String,
    pub name: String,
    pub author: String,
    pub is_light: bool,
    pub colors: ThemeColors,
}

pub fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() >= 6 {
        let r = u8::from_str_radix(&trimmed[0..2], 16).unwrap_or(200);
        let g = u8::from_str_radix(&trimmed[2..4], 16).unwrap_or(200);
        let b = u8::from_str_radix(&trimmed[4..6], 16).unwrap_or(200);
        return [r, g, b];
    }
    [200, 200, 200]
}

pub fn builtin_themes() -> Vec<ThemeDefinition> {
    vec![
        ThemeDefinition {
            id: "ferro-dark".into(),
            name: "Ferro Dark (Default)".into(),
            author: "FerroIDE".into(),
            is_light: false,
            colors: ThemeColors {
                bg_panel: "#14171D".into(),
                bg_window: "#181B22".into(),
                bg_editor: "#0F1116".into(),
                bg_toolbar: "#181B22".into(),
                bg_card: "#1E222A".into(),
                border: "#383E4A".into(),
                accent: "#F5823E".into(),
                selection: "#486CA8".into(),
                text_primary: "#DCE0E8".into(),
                text_muted: "#7A8496".into(),
                syntax_plain: "#DCE0E8".into(),
                syntax_keyword: "#CF8AE8".into(),
                syntax_type: "#66CCD6".into(),
                syntax_string: "#98D486".into(),
                syntax_comment: "#707C8E".into(),
                syntax_number: "#EBB36C".into(),
                syntax_macro: "#F08476".into(),
                syntax_api: "#70B2F8".into(),
            },
        },
        ThemeDefinition {
            id: "vscode-dark-plus".into(),
            name: "VS Code Dark+".into(),
            author: "FerroIDE".into(),
            is_light: false,
            colors: ThemeColors {
                bg_panel: "#252526".into(),
                bg_window: "#1E1E1E".into(),
                bg_editor: "#1E1E1E".into(),
                bg_toolbar: "#2D2D30".into(),
                bg_card: "#2D2D30".into(),
                border: "#3E3E42".into(),
                accent: "#007ACC".into(),
                selection: "#264F78".into(),
                text_primary: "#D4D4D4".into(),
                text_muted: "#858585".into(),
                syntax_plain: "#D4D4D4".into(),
                syntax_keyword: "#569CD6".into(),
                syntax_type: "#4EC9B0".into(),
                syntax_string: "#CE9178".into(),
                syntax_comment: "#6A9955".into(),
                syntax_number: "#B5CEA8".into(),
                syntax_macro: "#C586C0".into(),
                syntax_api: "#DCDCAA".into(),
            },
        },
        ThemeDefinition {
            id: "dracula".into(),
            name: "Dracula".into(),
            author: "FerroIDE".into(),
            is_light: false,
            colors: ThemeColors {
                bg_panel: "#21222C".into(),
                bg_window: "#282A36".into(),
                bg_editor: "#282A36".into(),
                bg_toolbar: "#191A21".into(),
                bg_card: "#343746".into(),
                border: "#44475A".into(),
                accent: "#BD93F9".into(),
                selection: "#44475A".into(),
                text_primary: "#F8F8F2".into(),
                text_muted: "#6272A4".into(),
                syntax_plain: "#F8F8F2".into(),
                syntax_keyword: "#FF79C6".into(),
                syntax_type: "#8BE9FD".into(),
                syntax_string: "#F1FA8C".into(),
                syntax_comment: "#6272A4".into(),
                syntax_number: "#BD93F9".into(),
                syntax_macro: "#FFB86C".into(),
                syntax_api: "#50FA7B".into(),
            },
        },
        ThemeDefinition {
            id: "nord".into(),
            name: "Nord".into(),
            author: "FerroIDE".into(),
            is_light: false,
            colors: ThemeColors {
                bg_panel: "#2E3440".into(),
                bg_window: "#3B4252".into(),
                bg_editor: "#242933".into(),
                bg_toolbar: "#2E3440".into(),
                bg_card: "#3B4252".into(),
                border: "#4C566A".into(),
                accent: "#88C0D0".into(),
                selection: "#434C5E".into(),
                text_primary: "#ECEFF4".into(),
                text_muted: "#81A1C1".into(),
                syntax_plain: "#D8DEE9".into(),
                syntax_keyword: "#81A1C1".into(),
                syntax_type: "#8FBCBB".into(),
                syntax_string: "#A3BE8C".into(),
                syntax_comment: "#616E88".into(),
                syntax_number: "#B48EAD".into(),
                syntax_macro: "#D08770".into(),
                syntax_api: "#88C0D0".into(),
            },
        },
        ThemeDefinition {
            id: "tokyo-night".into(),
            name: "Tokyo Night".into(),
            author: "FerroIDE".into(),
            is_light: false,
            colors: ThemeColors {
                bg_panel: "#16161E".into(),
                bg_window: "#1A1B26".into(),
                bg_editor: "#1A1B26".into(),
                bg_toolbar: "#16161E".into(),
                bg_card: "#24283B".into(),
                border: "#414868".into(),
                accent: "#7AA2F7".into(),
                selection: "#33467C".into(),
                text_primary: "#C0CAF5".into(),
                text_muted: "#565F89".into(),
                syntax_plain: "#C0CAF5".into(),
                syntax_keyword: "#BB9AF7".into(),
                syntax_type: "#2AC3DE".into(),
                syntax_string: "#9ECE6A".into(),
                syntax_comment: "#565F89".into(),
                syntax_number: "#FF9E64".into(),
                syntax_macro: "#F7768E".into(),
                syntax_api: "#7AA2F7".into(),
            },
        },
        ThemeDefinition {
            id: "solarized-light".into(),
            name: "Solarized Light".into(),
            author: "FerroIDE".into(),
            is_light: true,
            colors: ThemeColors {
                bg_panel: "#EEE8D5".into(),
                bg_window: "#FDF6E3".into(),
                bg_editor: "#FDF6E3".into(),
                bg_toolbar: "#E6DFCB".into(),
                bg_card: "#F5EEDB".into(),
                border: "#D3CBB8".into(),
                accent: "#268BD2".into(),
                selection: "#B5D5FF".into(),
                text_primary: "#2F3D44".into(),
                text_muted: "#657B83".into(),
                syntax_plain: "#334147".into(),
                syntax_keyword: "#859900".into(),
                syntax_type: "#B58900".into(),
                syntax_string: "#2AA198".into(),
                syntax_comment: "#93A1A1".into(),
                syntax_number: "#D33682".into(),
                syntax_macro: "#CB4B16".into(),
                syntax_api: "#268BD2".into(),
            },
        },
    ]
}

/// Load custom `.json` theme files from a directory.
pub fn load_themes_from_dir(dir: &Path) -> Vec<ThemeDefinition> {
    let mut loaded = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return loaded;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(theme) = serde_json::from_str::<ThemeDefinition>(&raw) {
                    loaded.push(theme);
                }
            }
        }
    }
    loaded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colors_and_builtin_themes() {
        assert_eq!(parse_hex_rgb("#F5823E"), [0xF5, 0x82, 0x3E]);
        assert_eq!(parse_hex_rgb("007ACC"), [0x00, 0x7A, 0xCC]);
        assert!(builtin_themes().len() >= 6);
    }
}
