use egui::{InputState, Key};
use ferro_core::KeyChord;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ProjectSearchHit {
    pub file: PathBuf,
    pub line: usize,
    pub preview: String,
}

/// Compute 1-based `(line, col)` from a character index inside `text`.
pub fn line_col_from_char_idx(text: &str, char_idx: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (i, ch) in text.chars().enumerate() {
        if i >= char_idx {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Compute character index of the start of 1-based `target_line`.
pub fn char_idx_of_line(text: &str, target_line: usize) -> usize {
    if target_line <= 1 {
        return 0;
    }
    let mut line = 1usize;
    for (i, ch) in text.chars().enumerate() {
        if ch == '\n' {
            line += 1;
            if line == target_line {
                return i + 1;
            }
        }
    }
    text.chars().count()
}

fn current_line_index(text: &str, char_idx: usize) -> (Vec<String>, usize, usize) {
    let lines: Vec<String> = text.split('\n').map(ToOwned::to_owned).collect();
    let (ln, col) = line_col_from_char_idx(text, char_idx);
    let idx = ln.saturating_sub(1).min(lines.len().saturating_sub(1));
    (lines, idx, col.saturating_sub(1))
}

fn rebuild_and_cursor(lines: &[String], target_line: usize, target_col: usize) -> (String, usize) {
    let joined = lines.join("\n");
    let line_start = char_idx_of_line(&joined, target_line + 1);
    let line_len = lines
        .get(target_line)
        .map(|l| l.chars().count())
        .unwrap_or(0);
    (joined, line_start + target_col.min(line_len))
}

/// Duplicate current line (`Ctrl+D`).
pub fn duplicate_line(text: &str, char_idx: usize) -> (String, usize) {
    let (mut lines, idx, col) = current_line_index(text, char_idx);
    let copy = lines[idx].clone();
    lines.insert(idx + 1, copy);
    rebuild_and_cursor(&lines, idx + 1, col)
}

/// Delete current line (`Ctrl+Shift+K`).
pub fn delete_line(text: &str, char_idx: usize) -> (String, usize) {
    let (mut lines, idx, col) = current_line_index(text, char_idx);
    if lines.len() <= 1 {
        return (String::new(), 0);
    }
    lines.remove(idx);
    let next_idx = idx.min(lines.len().saturating_sub(1));
    rebuild_and_cursor(&lines, next_idx, col)
}

/// Move current line up (`Alt+Up`).
pub fn move_line_up(text: &str, char_idx: usize) -> (String, usize) {
    let (mut lines, idx, col) = current_line_index(text, char_idx);
    if idx == 0 {
        return (text.to_string(), char_idx);
    }
    lines.swap(idx, idx - 1);
    rebuild_and_cursor(&lines, idx - 1, col)
}

/// Move current line down (`Alt+Down`).
pub fn move_line_down(text: &str, char_idx: usize) -> (String, usize) {
    let (mut lines, idx, col) = current_line_index(text, char_idx);
    if idx + 1 >= lines.len() {
        return (text.to_string(), char_idx);
    }
    lines.swap(idx, idx + 1);
    rebuild_and_cursor(&lines, idx + 1, col)
}

/// Toggle `// ` line comment preserving leading whitespace (`Ctrl+/`).
pub fn toggle_line_comment(text: &str, char_idx: usize) -> (String, usize) {
    let (mut lines, idx, col) = current_line_index(text, char_idx);
    let line = &mut lines[idx];
    let trimmed = line.trim_start();
    let indent_bytes = line.len() - trimmed.len();
    let new_col = if let Some(rest) = trimmed.strip_prefix("// ") {
        *line = format!("{}{}", &line[..indent_bytes], rest);
        col.saturating_sub(3)
    } else if let Some(rest) = trimmed.strip_prefix("//") {
        *line = format!("{}{}", &line[..indent_bytes], rest);
        col.saturating_sub(2)
    } else {
        *line = format!("{}// {}", &line[..indent_bytes], trimmed);
        col + 3
    };
    rebuild_and_cursor(&lines, idx, new_col)
}

/// Find all `(start_char, end_char)` matches in `text`.
pub fn find_all_matches(text: &str, query: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let hay = if case_sensitive {
        text.to_string()
    } else {
        text.to_lowercase()
    };
    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };

    let mut out = Vec::new();
    let mut byte_pos = 0usize;
    while let Some(rel) = hay[byte_pos..].find(&needle) {
        let abs_start = byte_pos + rel;
        let abs_end = abs_start + needle.len();
        let char_start = hay[..abs_start].chars().count();
        let char_end = char_start + needle.chars().count();
        out.push((char_start, char_end));
        byte_pos = abs_end;
        if out.len() >= 2000 {
            break;
        }
    }
    out
}

/// Replace a single character range `(start_char, end_char)` with `replacement`.
pub fn replace_char_range(text: &str, start_char: usize, end_char: usize, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len() + replacement.len());
    for (i, ch) in text.chars().enumerate() {
        if i == start_char {
            out.push_str(replacement);
        }
        if i < start_char || i >= end_char {
            out.push(ch);
        }
    }
    if start_char >= text.chars().count() {
        out.push_str(replacement);
    }
    out
}

/// Fast synchronous project-wide text search across workspace files.
pub fn search_project_files(
    files: &[PathBuf],
    query: &str,
    case_sensitive: bool,
) -> Vec<ProjectSearchHit> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };
    let mut hits = Vec::new();
    for path in files {
        let Ok(content) = std::fs::read_to_string(path) else {
            continue;
        };
        for (idx, line) in content.lines().enumerate() {
            let matched = if case_sensitive {
                line.contains(&needle)
            } else {
                line.to_lowercase().contains(&needle)
            };
            if matched {
                hits.push(ProjectSearchHit {
                    file: path.clone(),
                    line: idx + 1,
                    preview: line.trim().chars().take(110).collect(),
                });
                if hits.len() >= 250 {
                    return hits;
                }
            }
        }
    }
    hits
}

/// Check whether a configurable `KeyChord` was pressed in this frame's `egui::InputState`.
pub fn chord_pressed(input: &InputState, chord: &KeyChord) -> bool {
    let Some(key) = str_to_egui_key(&chord.key) else {
        return false;
    };
    let mods = input.modifiers;
    let ctrl_ok = (mods.ctrl || mods.command) == chord.ctrl;
    let shift_ok = mods.shift == chord.shift;
    let alt_ok = mods.alt == chord.alt;
    ctrl_ok && shift_ok && alt_ok && input.key_pressed(key)
}

/// Capture any newly pressed key combination for the Hotkey Recorder in Settings.
pub fn capture_pressed_chord(input: &InputState) -> Option<KeyChord> {
    for &key in ALL_BINDABLE_KEYS {
        if input.key_pressed(key) {
            if key == Key::Escape {
                return None;
            }
            return Some(KeyChord {
                ctrl: input.modifiers.ctrl || input.modifiers.command,
                shift: input.modifiers.shift,
                alt: input.modifiers.alt,
                key: egui_key_to_str(key).to_string(),
            });
        }
    }
    None
}

const ALL_BINDABLE_KEYS: &[Key] = &[
    Key::A, Key::B, Key::C, Key::D, Key::E, Key::F, Key::G, Key::H, Key::I, Key::J, Key::K, Key::L,
    Key::M, Key::N, Key::O, Key::P, Key::Q, Key::R, Key::S, Key::T, Key::U, Key::V, Key::W, Key::X,
    Key::Y, Key::Z,
    Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7,
    Key::Num8, Key::Num9,
    Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10,
    Key::F11, Key::F12,
    Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight,
    Key::Space, Key::Tab, Key::Enter, Key::Comma, Key::Slash, Key::Backtick, Key::Equals,
    Key::Minus,
];

fn egui_key_to_str(key: Key) -> &'static str {
    match key {
        Key::A => "A", Key::B => "B", Key::C => "C", Key::D => "D", Key::E => "E",
        Key::F => "F", Key::G => "G", Key::H => "H", Key::I => "I", Key::J => "J",
        Key::K => "K", Key::L => "L", Key::M => "M", Key::N => "N", Key::O => "O",
        Key::P => "P", Key::Q => "Q", Key::R => "R", Key::S => "S", Key::T => "T",
        Key::U => "U", Key::V => "V", Key::W => "W", Key::X => "X", Key::Y => "Y",
        Key::Z => "Z",
        Key::Num0 => "0", Key::Num1 => "1", Key::Num2 => "2", Key::Num3 => "3",
        Key::Num4 => "4", Key::Num5 => "5", Key::Num6 => "6", Key::Num7 => "7",
        Key::Num8 => "8", Key::Num9 => "9",
        Key::F1 => "F1", Key::F2 => "F2", Key::F3 => "F3", Key::F4 => "F4",
        Key::F5 => "F5", Key::F6 => "F6", Key::F7 => "F7", Key::F8 => "F8",
        Key::F9 => "F9", Key::F10 => "F10", Key::F11 => "F11", Key::F12 => "F12",
        Key::ArrowUp => "ArrowUp", Key::ArrowDown => "ArrowDown",
        Key::ArrowLeft => "ArrowLeft", Key::ArrowRight => "ArrowRight",
        Key::Space => "Space", Key::Tab => "Tab", Key::Enter => "Enter",
        Key::Comma => "Comma", Key::Slash => "Slash", Key::Backtick => "Backtick",
        Key::Equals => "Equals", Key::Minus => "Minus",
        _ => "Unknown",
    }
}

fn str_to_egui_key(s: &str) -> Option<Key> {
    ALL_BINDABLE_KEYS
        .iter()
        .copied()
        .find(|&k| egui_key_to_str(k).eq_ignore_ascii_case(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_editing_operations_work_cleanly() {
        let src = "line1\nline2\nline3";
        let (dup, _) = duplicate_line(src, 7);
        assert_eq!(dup, "line1\nline2\nline2\nline3");

        let (moved_up, _) = move_line_up(src, 7);
        assert_eq!(moved_up, "line2\nline1\nline3");

        let (moved_dn, _) = move_line_down(src, 7);
        assert_eq!(moved_dn, "line1\nline3\nline2");

        let (commented, _) = toggle_line_comment("  let x = 1;", 4);
        assert_eq!(commented, "  // let x = 1;");
        let (uncommented, _) = toggle_line_comment(&commented, 4);
        assert_eq!(uncommented, "  let x = 1;");

        let (del, _) = delete_line(src, 7);
        assert_eq!(del, "line1\nline3");

        let matches = find_all_matches("Hello hello HELLO", "hello", false);
        assert_eq!(matches, vec![(0, 5), (6, 11), (12, 17)]);
    }
}
