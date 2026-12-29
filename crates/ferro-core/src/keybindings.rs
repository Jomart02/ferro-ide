use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// All bindable IDE actions with sensible VS Code-style defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ActionId {
    SaveFile,
    FindInFile,
    ReplaceInFile,
    FindInProject,
    CommandPalette,
    OpenSettings,
    ToggleFullscreen,
    VerifyProject,
    UploadFlash,
    ToggleSidebar,
    ToggleBottomDock,
    ToggleTerminal,
    LspComplete,
    DuplicateLine,
    DeleteLine,
    MoveLineUp,
    MoveLineDown,
    ToggleComment,
    CloseTab,
    NextTab,
    ZoomIn,
    ZoomOut,
}

impl ActionId {
    pub fn all() -> &'static [ActionId] {
        &[
            Self::SaveFile,
            Self::FindInFile,
            Self::ReplaceInFile,
            Self::FindInProject,
            Self::CommandPalette,
            Self::OpenSettings,
            Self::ToggleFullscreen,
            Self::VerifyProject,
            Self::UploadFlash,
            Self::ToggleSidebar,
            Self::ToggleBottomDock,
            Self::ToggleTerminal,
            Self::LspComplete,
            Self::DuplicateLine,
            Self::DeleteLine,
            Self::MoveLineUp,
            Self::MoveLineDown,
            Self::ToggleComment,
            Self::CloseTab,
            Self::NextTab,
            Self::ZoomIn,
            Self::ZoomOut,
        ]
    }

    pub fn key_name(self) -> &'static str {
        match self {
            Self::SaveFile => "save_file",
            Self::FindInFile => "find_in_file",
            Self::ReplaceInFile => "replace_in_file",
            Self::FindInProject => "find_in_project",
            Self::CommandPalette => "command_palette",
            Self::OpenSettings => "open_settings",
            Self::ToggleFullscreen => "toggle_fullscreen",
            Self::VerifyProject => "verify_project",
            Self::UploadFlash => "upload_flash",
            Self::ToggleSidebar => "toggle_sidebar",
            Self::ToggleBottomDock => "toggle_bottom_dock",
            Self::ToggleTerminal => "toggle_terminal",
            Self::LspComplete => "lsp_complete",
            Self::DuplicateLine => "duplicate_line",
            Self::DeleteLine => "delete_line",
            Self::MoveLineUp => "move_line_up",
            Self::MoveLineDown => "move_line_down",
            Self::ToggleComment => "toggle_comment",
            Self::CloseTab => "close_tab",
            Self::NextTab => "next_tab",
            Self::ZoomIn => "zoom_in",
            Self::ZoomOut => "zoom_out",
        }
    }

    pub fn label_ru_en(self) -> (&'static str, &'static str) {
        match self {
            Self::SaveFile => ("Сохранить файл", "Save File"),
            Self::FindInFile => ("Поиск в файле", "Find in File"),
            Self::ReplaceInFile => ("Поиск и замена в файле", "Replace in File"),
            Self::FindInProject => ("Поиск по всему проекту", "Find in Project"),
            Self::CommandPalette => ("Палитра команд", "Command Palette"),
            Self::OpenSettings => ("Открыть настройки", "Open Settings"),
            Self::ToggleFullscreen => ("Полноэкранный режим", "Toggle Fullscreen"),
            Self::VerifyProject => ("Проверить / Собрать проект", "Verify / Build Project"),
            Self::UploadFlash => ("Прошить устройство", "Upload / Flash Device"),
            Self::ToggleSidebar => ("Показать / скрыть левую панель", "Toggle Left Sidebar"),
            Self::ToggleBottomDock => ("Показать / скрыть нижнюю панель", "Toggle Bottom Dock"),
            Self::ToggleTerminal => ("Открыть / скрыть Терминал", "Toggle Terminal"),
            Self::LspComplete => ("Автодополнение LSP", "Trigger LSP Autocomplete"),
            Self::DuplicateLine => ("Дублировать текущую строку", "Duplicate Current Line"),
            Self::DeleteLine => ("Удалить текущую строку", "Delete Current Line"),
            Self::MoveLineUp => ("Переместить строку вверх", "Move Line Up"),
            Self::MoveLineDown => ("Переместить строку вниз", "Move Line Down"),
            Self::ToggleComment => ("Закомментировать / раскомментировать строку", "Toggle Line Comment"),
            Self::CloseTab => ("Закрыть активную вкладку", "Close Active Tab"),
            Self::NextTab => ("Следующая вкладка", "Next Tab"),
            Self::ZoomIn => ("Увеличить шрифт редактора", "Zoom Editor In"),
            Self::ZoomOut => ("Уменьшить шрифт редактора", "Zoom Editor Out"),
        }
    }

    pub fn default_shortcut(self) -> KeyChord {
        match self {
            Self::SaveFile => KeyChord::ctrl("S"),
            Self::FindInFile => KeyChord::ctrl("F"),
            Self::ReplaceInFile => KeyChord::ctrl("H"),
            Self::FindInProject => KeyChord::ctrl_shift("F"),
            Self::CommandPalette => KeyChord::ctrl_shift("P"),
            Self::OpenSettings => KeyChord::ctrl("Comma"),
            Self::ToggleFullscreen => KeyChord::bare("F11"),
            Self::VerifyProject => KeyChord::ctrl("R"),
            Self::UploadFlash => KeyChord::ctrl("U"),
            Self::ToggleSidebar => KeyChord::ctrl("B"),
            Self::ToggleBottomDock => KeyChord::ctrl("J"),
            Self::ToggleTerminal => KeyChord::ctrl("Backtick"),
            Self::LspComplete => KeyChord::ctrl("Space"),
            Self::DuplicateLine => KeyChord::ctrl("D"),
            Self::DeleteLine => KeyChord::ctrl_shift("K"),
            Self::MoveLineUp => KeyChord::alt("ArrowUp"),
            Self::MoveLineDown => KeyChord::alt("ArrowDown"),
            Self::ToggleComment => KeyChord::ctrl("Slash"),
            Self::CloseTab => KeyChord::ctrl("W"),
            Self::NextTab => KeyChord::ctrl("Tab"),
            Self::ZoomIn => KeyChord::ctrl("Equals"),
            Self::ZoomOut => KeyChord::ctrl("Minus"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyChord {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
}

impl KeyChord {
    pub fn bare(key: &str) -> Self {
        Self {
            ctrl: false,
            shift: false,
            alt: false,
            key: key.to_string(),
        }
    }

    pub fn ctrl(key: &str) -> Self {
        Self {
            ctrl: true,
            shift: false,
            alt: false,
            key: key.to_string(),
        }
    }

    pub fn ctrl_shift(key: &str) -> Self {
        Self {
            ctrl: true,
            shift: true,
            alt: false,
            key: key.to_string(),
        }
    }

    pub fn alt(key: &str) -> Self {
        Self {
            ctrl: false,
            shift: false,
            alt: true,
            key: key.to_string(),
        }
    }

    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        let nice_key = match self.key.as_str() {
            "Comma" => ",",
            "Slash" => "/",
            "Backtick" => "`",
            "Equals" => "+",
            "Minus" => "-",
            "ArrowUp" => "Up",
            "ArrowDown" => "Down",
            "ArrowLeft" => "Left",
            "ArrowRight" => "Right",
            other => other,
        };
        parts.push(nice_key);
        parts.join("+")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct KeybindingsConfig {
    #[serde(default)]
    pub overrides: BTreeMap<String, KeyChord>,
}

impl KeybindingsConfig {
    pub fn get(&self, action: ActionId) -> KeyChord {
        self.overrides
            .get(action.key_name())
            .cloned()
            .unwrap_or_else(|| action.default_shortcut())
    }

    pub fn set(&mut self, action: ActionId, chord: KeyChord) {
        if chord == action.default_shortcut() {
            self.overrides.remove(action.key_name());
        } else {
            self.overrides.insert(action.key_name().to_string(), chord);
        }
    }

    pub fn reset(&mut self, action: ActionId) {
        self.overrides.remove(action.key_name());
    }

    pub fn reset_all(&mut self) {
        self.overrides.clear();
    }

    pub fn is_customized(&self, action: ActionId) -> bool {
        self.overrides.contains_key(action.key_name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keybindings_default_override_and_reset() {
        let mut kb = KeybindingsConfig::default();
        assert_eq!(kb.get(ActionId::ToggleFullscreen).display(), "F11");
        assert_eq!(kb.get(ActionId::MoveLineUp).display(), "Alt+Up");

        kb.set(ActionId::ToggleFullscreen, KeyChord::alt("Enter"));
        assert!(kb.is_customized(ActionId::ToggleFullscreen));
        assert_eq!(kb.get(ActionId::ToggleFullscreen).display(), "Alt+Enter");

        kb.reset(ActionId::ToggleFullscreen);
        assert!(!kb.is_customized(ActionId::ToggleFullscreen));
        assert_eq!(kb.get(ActionId::ToggleFullscreen).display(), "F11");
    }
}
