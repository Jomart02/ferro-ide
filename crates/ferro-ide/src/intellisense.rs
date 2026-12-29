use crate::theme_ui::UiPalette;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use ferro_core::{CompletionKind, LspCompletionItem, ProjectLanguage};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletionTrigger {
    Identifier,
    Member(String),
    Path(String),
    Include,
}

#[derive(Debug, Clone)]
pub struct CursorContext {
    pub line: u32,
    pub col_utf16: u32,
    pub prefix_start_char: usize,
    pub cursor_char: usize,
    pub prefix: String,
    pub trigger: CompletionTrigger,
}

#[derive(Debug, Clone)]
pub struct CompletionSuggestion {
    pub label: String,
    pub detail: String,
    pub insert_text: String,
    pub kind: CompletionKind,
    pub from_lsp: bool,
    /// Move cursor left by N characters after inserting (e.g. `1` to land inside `()`).
    pub cursor_back: usize,
    score: i32,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct SignatureHint {
    pub name: String,
    pub signature: &'static str,
    pub active_arg: usize,
}

#[derive(Debug, Default)]
pub struct IntelliSenseState {
    pub open: bool,
    pub suggestions: Vec<CompletionSuggestion>,
    pub selected: usize,
    pub context: Option<CursorContext>,
    pub signature_hint: Option<SignatureHint>,
    pub anchor_pos: Option<Pos2>,
    pub lsp_items: Vec<LspCompletionItem>,
    pub last_change_time: f64,
    pub lsp_dirty: bool,
    pub last_trigger_char: Option<usize>,
}

impl IntelliSenseState {
    pub fn close(&mut self) {
        self.open = false;
        self.suggestions.clear();
        self.selected = 0;
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.suggestions.is_empty() {
            self.selected = 0;
            return;
        }
        let len = self.suggestions.len() as isize;
        self.selected = ((self.selected as isize + delta).rem_euclid(len)) as usize;
    }
}

/// Converts a character offset in `text` to a byte offset safely.
pub fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

/// Computes exact LSP `(line, col_utf16)` and completion trigger/prefix at `cursor_char`.
pub fn extract_cursor_context(text: &str, cursor_char: usize) -> CursorContext {
    let byte_pos = char_to_byte(text, cursor_char);
    let before = &text[..byte_pos];

    let mut line: u32 = 0;
    let mut line_start_byte: usize = 0;
    for (idx, ch) in before.char_indices() {
        if ch == '\n' {
            line += 1;
            line_start_byte = idx + 1;
        }
    }
    let line_before = &before[line_start_byte..];
    let col_utf16 = line_before.encode_utf16().count() as u32;

    // 1. Check `#include <...` or `#include "...`
    let trimmed_line = line_before.trim_start();
    if let Some(after_inc) = trimmed_line.strip_prefix("#include") {
        let after_ws = after_inc.trim_start();
        if let Some(delim) = after_ws.chars().next().filter(|&c| c == '<' || c == '"') {
            let after_delim = &after_ws[delim.len_utf8()..];
            if !after_delim.contains('>') && !after_delim.contains('"') {
                let prefix = after_delim.to_string();
                let prefix_chars = prefix.chars().count();
                return CursorContext {
                    line,
                    col_utf16,
                    prefix_start_char: cursor_char.saturating_sub(prefix_chars),
                    cursor_char,
                    prefix,
                    trigger: CompletionTrigger::Include,
                };
            }
        }
    }

    // 2. Extract identifier prefix directly before cursor
    let chars_before: Vec<char> = line_before.chars().collect();
    let mut id_start = chars_before.len();
    while id_start > 0 && is_ident_char(chars_before[id_start - 1]) {
        id_start -= 1;
    }
    let prefix: String = chars_before[id_start..].iter().collect();
    let prefix_chars = chars_before.len() - id_start;
    let prefix_start_char = cursor_char.saturating_sub(prefix_chars);

    // 3. Check member (`.` / `->`) or path (`::`) immediately before identifier
    let before_id: String = chars_before[..id_start].iter().collect();
    let before_id_trim = before_id.trim_end();

    if let Some(rest) = before_id_trim.strip_suffix("::") {
        let ns = extract_trailing_ident(rest);
        return CursorContext {
            line,
            col_utf16,
            prefix_start_char,
            cursor_char,
            prefix,
            trigger: CompletionTrigger::Path(ns),
        };
    }

    if let Some(rest) = before_id_trim
        .strip_suffix("->")
        .or_else(|| before_id_trim.strip_suffix('.'))
    {
        let owner = extract_trailing_ident(rest);
        return CursorContext {
            line,
            col_utf16,
            prefix_start_char,
            cursor_char,
            prefix,
            trigger: CompletionTrigger::Member(owner),
        };
    }

    CursorContext {
        line,
        col_utf16,
        prefix_start_char,
        cursor_char,
        prefix,
        trigger: CompletionTrigger::Identifier,
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn extract_trailing_ident(s: &str) -> String {
    let trimmed = s.trim_end();
    let chars: Vec<char> = trimmed.chars().collect();
    let mut i = chars.len();
    while i > 0 && is_ident_char(chars[i - 1]) {
        i -= 1;
    }
    chars[i..].iter().collect()
}

/// Detects if the cursor is inside a known function call `foo(arg1, |)` and returns its signature.
pub fn extract_signature_hint(
    text: &str,
    cursor_char: usize,
    lang: ProjectLanguage,
) -> Option<SignatureHint> {
    let byte_pos = char_to_byte(text, cursor_char);
    let before = &text[..byte_pos];

    let mut depth = 0i32;
    let mut commas = 0usize;
    let mut open_paren_byte = None;

    for (idx, ch) in before.char_indices().rev() {
        match ch {
            ')' => depth += 1,
            '(' => {
                if depth == 0 {
                    open_paren_byte = Some(idx);
                    break;
                }
                depth -= 1;
            }
            ',' if depth == 0 => commas += 1,
            ';' | '{' | '}' if depth == 0 => break,
            _ => {}
        }
    }

    let paren_idx = open_paren_byte?;
    let call_prefix = before[..paren_idx].trim_end();
    let fn_name = extract_trailing_ident(call_prefix);
    if fn_name.is_empty() {
        return None;
    }

    let sig = lookup_signature(&fn_name, lang)?;
    Some(SignatureHint {
        name: fn_name,
        signature: sig,
        active_arg: commas,
    })
}

/// Collects, merges, deduplicates, and ranks completions from:
/// 1. Live LSP (`clangd` / `rust-analyzer`)
/// 2. Local symbols parsed from the active file & all open tabs
/// 3. Built-in Arduino C++ / Embedded Rust API dictionaries & installed headers/crates
#[allow(clippy::too_many_arguments)]
pub fn collect_completions(
    active_text: &str,
    other_tabs: &[&str],
    cursor_char: usize,
    lang: ProjectLanguage,
    lsp_items: &[LspCompletionItem],
    installed_headers: &[String],
    project_crates: &[String],
    manual_trigger: bool,
) -> (CursorContext, Vec<CompletionSuggestion>) {
    let ctx = extract_cursor_context(active_text, cursor_char);

    // For automatic popup while typing, require a trigger (`.`, `::`, `#include <`) or >= 2 chars
    let should_show = manual_trigger
        || match &ctx.trigger {
            CompletionTrigger::Include
            | CompletionTrigger::Member(_)
            | CompletionTrigger::Path(_) => true,
            CompletionTrigger::Identifier => ctx.prefix.len() >= 2,
        };

    if !should_show {
        return (ctx, Vec::new());
    }

    let mut raw: Vec<CompletionSuggestion> = Vec::new();
    let prefix_low = ctx.prefix.to_ascii_lowercase();

    // 1. Live LSP completions (highest boost!)
    for item in lsp_items {
        if let Some(score) = match_score(&item.label, &ctx.prefix, &prefix_low) {
            let clean_insert = strip_lsp_snippet_placeholders(&item.insert_text);
            let cursor_back = if clean_insert.ends_with("()") { 1 } else { 0 };
            raw.push(CompletionSuggestion {
                label: item.label.clone(),
                detail: item.detail.clone().unwrap_or_default(),
                insert_text: clean_insert,
                kind: item.kind,
                from_lsp: true,
                cursor_back,
                score: score + 250,
            });
        }
    }

    match &ctx.trigger {
        CompletionTrigger::Include => {
            add_cpp_headers(&mut raw, &ctx.prefix, &prefix_low, installed_headers);
        }
        CompletionTrigger::Member(owner) => {
            add_member_completions(&mut raw, owner, lang, &ctx.prefix, &prefix_low);
        }
        CompletionTrigger::Path(ns) => {
            add_path_completions(&mut raw, ns, lang, &ctx.prefix, &prefix_low, project_crates);
        }
        CompletionTrigger::Identifier => {
            // Local file + open tabs symbols
            let mut local_syms = Vec::new();
            extract_local_symbols(active_text, lang, &mut local_syms);
            for other in other_tabs {
                extract_local_symbols(other, lang, &mut local_syms);
            }
            for (name, kind, detail) in local_syms {
                if name == ctx.prefix {
                    continue;
                }
                if let Some(score) = match_score(&name, &ctx.prefix, &prefix_low) {
                    let is_fn = kind == CompletionKind::Function;
                    raw.push(CompletionSuggestion {
                        insert_text: if is_fn {
                            format!("{}()", name)
                        } else {
                            name.clone()
                        },
                        label: name,
                        detail,
                        kind,
                        from_lsp: false,
                        cursor_back: if is_fn { 1 } else { 0 },
                        score: score + 140,
                    });
                }
            }

            // Project Cargo crates (Rust)
            if lang == ProjectLanguage::Rust {
                for cr in project_crates {
                    let ident = cr.replace('-', "_");
                    if let Some(score) = match_score(&ident, &ctx.prefix, &prefix_low) {
                        raw.push(CompletionSuggestion {
                            label: ident.clone(),
                            detail: format!("crate {}", cr),
                            insert_text: ident,
                            kind: CompletionKind::Module,
                            from_lsp: false,
                            cursor_back: 0,
                            score: score + 120,
                        });
                    }
                }
            }

            // Built-in language & embedded SDK API
            add_builtin_api(&mut raw, lang, &ctx.prefix, &prefix_low);
        }
    }

    // Sort by score descending, then alphabetically, and deduplicate by label
    raw.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.label.len().cmp(&b.label.len()))
            .then_with(|| a.label.cmp(&b.label))
    });

    let mut seen = HashSet::new();
    let mut deduped = Vec::with_capacity(raw.len().min(18));
    for item in raw {
        if seen.insert(item.label.clone()) {
            deduped.push(item);
            if deduped.len() >= 18 {
                break;
            }
        }
    }

    (ctx, deduped)
}

/// Applies the selected completion suggestion at the exact cursor prefix range.
/// Returns `(updated_text, new_cursor_char)`.
pub fn apply_completion(
    text: &str,
    ctx: &CursorContext,
    item: &CompletionSuggestion,
) -> (String, usize) {
    let start_b = char_to_byte(text, ctx.prefix_start_char);
    let end_b = char_to_byte(text, ctx.cursor_char);
    let mut insert = item.insert_text.clone();
    let mut cursor_back = item.cursor_back;

    // Avoid duplicate `()` if the next character in the editor is already `(`
    if insert.ends_with("()") && text[end_b..].starts_with('(') {
        insert.truncate(insert.len() - 2);
        cursor_back = 0;
    }

    let mut out = String::with_capacity(text.len() + insert.len());
    out.push_str(&text[..start_b]);
    out.push_str(&insert);
    out.push_str(&text[end_b..]);

    let inserted_chars = insert.chars().count();
    let new_cursor = (ctx.prefix_start_char + inserted_chars).saturating_sub(cursor_back);
    (out, new_cursor)
}

fn match_score(candidate: &str, prefix: &str, prefix_low: &str) -> Option<i32> {
    if prefix.is_empty() {
        return Some(50);
    }
    if candidate == prefix {
        return Some(10); // Exact match already typed — keep low so longer matches rank above
    }
    if candidate.starts_with(prefix) {
        return Some(100 - (candidate.len() as i32).min(40));
    }
    let cand_low = candidate.to_ascii_lowercase();
    if cand_low.starts_with(prefix_low) {
        return Some(80 - (candidate.len() as i32).min(35));
    }
    if cand_low.contains(prefix_low) {
        return Some(40 - (candidate.len() as i32).min(30));
    }
    None
}

fn strip_lsp_snippet_placeholders(s: &str) -> String {
    // Strip simple `$0`, `$1`, `${1:name}` if an LSP returns snippet syntax despite snippetSupport=false
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            if i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
                i += 2;
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                if let Some(end) = s[i..].find('}') {
                    let inner = &s[i + 2..i + end];
                    if let Some((_, default_val)) = inner.split_once(':') {
                        out.push_str(default_val);
                    }
                    i += end + 1;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Fast local symbol extractor for C++ and Rust (runs in <0.1 ms per keystroke).
fn extract_local_symbols(
    text: &str,
    lang: ProjectLanguage,
    out: &mut Vec<(String, CompletionKind, String)>,
) {
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with("/*") {
            continue;
        }

        match lang {
            ProjectLanguage::Cpp => {
                // `#define NAME ...`
                if let Some(rest) = line.strip_prefix("#define ") {
                    if let Some(name) = rest.split_whitespace().next() {
                        let clean = name.split('(').next().unwrap_or(name);
                        if is_valid_ident(clean) {
                            out.push((
                                clean.to_string(),
                                CompletionKind::Macro,
                                "#define".to_string(),
                            ));
                        }
                    }
                    continue;
                }

                // `struct/class/enum Name`
                for kw in ["struct ", "class ", "enum class ", "enum "] {
                    if let Some(rest) = line.strip_prefix(kw) {
                        let name: String = rest.chars().take_while(|&c| is_ident_char(c)).collect();
                        if is_valid_ident(&name) {
                            out.push((name, CompletionKind::Struct, kw.trim().to_string()));
                        }
                    }
                }

                // Function definitions: `void foo(int a)` / `int read_sensor()`
                if let Some(paren) = line.find('(') {
                    let head = line[..paren].trim();
                    let parts: Vec<&str> = head.split_whitespace().collect();
                    if parts.len() >= 2
                        && !matches!(parts[0], "if" | "for" | "while" | "switch" | "return" | "else")
                    {
                        let raw_name = parts.last().unwrap().trim_start_matches(['*', '&']);
                        if is_valid_ident(raw_name) && !raw_name.contains("::") {
                            let ret = parts[..parts.len() - 1].join(" ");
                            out.push((
                                raw_name.to_string(),
                                CompletionKind::Function,
                                format!("{} (...)", ret),
                            ));
                        }
                    }
                } else if let Some(eq) = line.find('=').or_else(|| line.find(';')) {
                    // Variable / const declarations: `const int LED_PIN = 13;`
                    let head = line[..eq].trim();
                    let parts: Vec<&str> = head.split_whitespace().collect();
                    if parts.len() >= 2
                        && !matches!(parts[0], "return" | "break" | "continue" | "case")
                    {
                        let raw_name = parts.last().unwrap().trim_start_matches(['*', '&']);
                        let clean = raw_name.split('[').next().unwrap_or(raw_name);
                        if is_valid_ident(clean) {
                            let is_const = parts.contains(&"const") || parts.contains(&"constexpr");
                            let ty = parts[..parts.len() - 1].join(" ");
                            out.push((
                                clean.to_string(),
                                if is_const {
                                    CompletionKind::Constant
                                } else {
                                    CompletionKind::Variable
                                },
                                ty,
                            ));
                        }
                    }
                }
            }
            ProjectLanguage::Rust => {
                let stripped = line
                    .strip_prefix("pub(crate) ")
                    .or_else(|| line.strip_prefix("pub "))
                    .unwrap_or(line);
                let stripped = stripped.strip_prefix("async ").unwrap_or(stripped);

                if let Some(rest) = stripped.strip_prefix("fn ") {
                    let name: String = rest.chars().take_while(|&c| is_ident_char(c)).collect();
                    if is_valid_ident(&name) {
                        let sig = line.split('{').next().unwrap_or(line).trim().to_string();
                        out.push((name, CompletionKind::Function, sig));
                    }
                } else if let Some(rest) = stripped.strip_prefix("let ") {
                    let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
                    let name: String = rest.chars().take_while(|&c| is_ident_char(c)).collect();
                    if is_valid_ident(&name) {
                        out.push((name, CompletionKind::Variable, "local var".to_string()));
                    }
                } else if let Some(rest) = stripped
                    .strip_prefix("const ")
                    .or_else(|| stripped.strip_prefix("static "))
                {
                    let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
                    let name: String = rest.chars().take_while(|&c| is_ident_char(c)).collect();
                    if is_valid_ident(&name) {
                        out.push((name, CompletionKind::Constant, "const".to_string()));
                    }
                } else {
                    for (kw, kind) in [
                        ("struct ", CompletionKind::Struct),
                        ("enum ", CompletionKind::Struct),
                        ("trait ", CompletionKind::Struct),
                        ("type ", CompletionKind::Struct),
                        ("mod ", CompletionKind::Module),
                    ] {
                        if let Some(rest) = stripped.strip_prefix(kw) {
                            let name: String =
                                rest.chars().take_while(|&c| is_ident_char(c)).collect();
                            if is_valid_ident(&name) {
                                out.push((name, kind, kw.trim().to_string()));
                            }
                        }
                    }
                }
            }
        }
    }
}

fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_') && chars.all(is_ident_char)
}

fn add_cpp_headers(
    out: &mut Vec<CompletionSuggestion>,
    prefix: &str,
    prefix_low: &str,
    installed_headers: &[String],
) {
    const STD_HEADERS: &[(&str, &str)] = &[
        ("Arduino.h", "Arduino Core API"),
        ("Wire.h", "I2C / TwoWire bus"),
        ("SPI.h", "SPI bus library"),
        ("Servo.h", "RC Servo motor control"),
        ("EEPROM.h", "On-chip EEPROM storage"),
        ("SoftwareSerial.h", "Software UART serial"),
        ("LiquidCrystal.h", "HD44780 LCD display"),
        ("LiquidCrystal_I2C.h", "I2C LCD display"),
        ("WiFi.h", "ESP32 / Pico W Wi-Fi"),
        ("stdint.h", "Fixed-width integer types"),
        ("math.h", "C Math functions"),
        ("string.h", "C string utilities"),
    ];

    for &(hdr, desc) in STD_HEADERS {
        if let Some(score) = match_score(hdr, prefix, prefix_low) {
            out.push(CompletionSuggestion {
                label: hdr.to_string(),
                detail: desc.to_string(),
                insert_text: hdr.to_string(),
                kind: CompletionKind::Header,
                from_lsp: false,
                cursor_back: 0,
                score: score + 90,
            });
        }
    }

    for hdr in installed_headers {
        if let Some(score) = match_score(hdr, prefix, prefix_low) {
            out.push(CompletionSuggestion {
                label: hdr.clone(),
                detail: "Installed library".to_string(),
                insert_text: hdr.clone(),
                kind: CompletionKind::Header,
                from_lsp: false,
                cursor_back: 0,
                score: score + 110,
            });
        }
    }
}

fn add_member_completions(
    out: &mut Vec<CompletionSuggestion>,
    owner: &str,
    lang: ProjectLanguage,
    prefix: &str,
    prefix_low: &str,
) {
    let entries: &[(&str, &str, &str, usize)] = match lang {
        ProjectLanguage::Cpp => match owner {
            "Serial" | "Serial1" | "Serial2" => &[
                ("begin", "void begin(unsigned long baud)", "begin()", 1),
                ("println", "size_t println(val)", "println()", 1),
                ("print", "size_t print(val)", "print()", 1),
                ("available", "int available()", "available()", 0),
                ("read", "int read()", "read()", 0),
                ("readString", "String readString()", "readString()", 0),
                ("readStringUntil", "String readStringUntil(char)", "readStringUntil()", 1),
                ("parseInt", "long parseInt()", "parseInt()", 0),
                ("parseFloat", "float parseFloat()", "parseFloat()", 0),
                ("write", "size_t write(uint8_t)", "write()", 1),
                ("flush", "void flush()", "flush()", 0),
                ("end", "void end()", "end()", 0),
            ],
            "Wire" | "Wire1" => &[
                ("begin", "void begin([addr])", "begin()", 0),
                ("beginTransmission", "void beginTransmission(uint8_t addr)", "beginTransmission()", 1),
                ("write", "size_t write(uint8_t data)", "write()", 1),
                ("endTransmission", "uint8_t endTransmission()", "endTransmission()", 0),
                ("requestFrom", "uint8_t requestFrom(addr, qty)", "requestFrom()", 1),
                ("available", "int available()", "available()", 0),
                ("read", "int read()", "read()", 0),
                ("setClock", "void setClock(uint32_t hz)", "setClock()", 1),
            ],
            "SPI" | "SPI1" => &[
                ("begin", "void begin()", "begin()", 0),
                ("beginTransaction", "void beginTransaction(SPISettings)", "beginTransaction()", 1),
                ("transfer", "uint8_t transfer(uint8_t val)", "transfer()", 1),
                ("transfer16", "uint16_t transfer16(uint16_t val)", "transfer16()", 1),
                ("endTransaction", "void endTransaction()", "endTransaction()", 0),
                ("end", "void end()", "end()", 0),
            ],
            "EEPROM" => &[
                ("read", "uint8_t read(int idx)", "read()", 1),
                ("write", "void write(int idx, uint8_t val)", "write()", 1),
                ("update", "void update(int idx, uint8_t val)", "update()", 1),
                ("get", "T& get(int idx, T& t)", "get()", 1),
                ("put", "const T& put(int idx, const T& t)", "put()", 1),
                ("length", "uint16_t length()", "length()", 0),
            ],
            _ => &[
                ("begin", "Initialize peripheral", "begin()", 0),
                ("attach", "Attach pin", "attach()", 1),
                ("write", "Write value", "write()", 1),
                ("read", "Read value", "read()", 0),
                ("length", "size_t length()", "length()", 0),
                ("c_str", "const char* c_str()", "c_str()", 0),
                ("trim", "void trim()", "trim()", 0),
                ("toInt", "long toInt()", "toInt()", 0),
                ("substring", "String substring(from, to)", "substring()", 1),
            ],
        },
        ProjectLanguage::Rust => {
            let own_low = owner.to_ascii_lowercase();
            if own_low.contains("led") || own_low.contains("pin") || own_low.contains("gpio") {
                &[
                    ("set_high", "OutputPin::set_high(&mut self)", "set_high()", 0),
                    ("set_low", "OutputPin::set_low(&mut self)", "set_low()", 0),
                    ("toggle", "StatefulOutputPin::toggle(&mut self)", "toggle()", 0),
                    ("is_high", "InputPin::is_high(&mut self)", "is_high()", 0),
                    ("is_low", "InputPin::is_low(&mut self)", "is_low()", 0),
                    ("into_output", "Configure pin as push-pull output", "into_output()", 0),
                    ("into_push_pull_output", "Configure RP2040/HAL output pin", "into_push_pull_output()", 0),
                    ("into_floating_input", "Configure pin as floating input", "into_floating_input()", 0),
                    ("into_pull_up_input", "Configure pin as pull-up input", "into_pull_up_input()", 0),
                ]
            } else if own_low.contains("delay") || own_low.contains("timer") {
                &[
                    ("delay_ms", "DelayNs::delay_ms(&mut self, ms: u32)", "delay_ms()", 1),
                    ("delay_us", "DelayNs::delay_us(&mut self, us: u32)", "delay_us()", 1),
                    ("delay_ns", "DelayNs::delay_ns(&mut self, ns: u32)", "delay_ns()", 1),
                ]
            } else {
                &[
                    ("unwrap", "Unwrap Option/Result", "unwrap()", 0),
                    ("expect", "Unwrap with message", "expect()", 1),
                    ("unwrap_or", "Default value on None/Err", "unwrap_or()", 1),
                    ("ok", "Convert Result to Option", "ok()", 0),
                    ("is_some", "bool", "is_some()", 0),
                    ("is_none", "bool", "is_none()", 0),
                    ("is_ok", "bool", "is_ok()", 0),
                    ("is_err", "bool", "is_err()", 0),
                    ("clone", "Clone value", "clone()", 0),
                    ("iter", "Create iterator", "iter()", 0),
                    ("into_iter", "Consume into iterator", "into_iter()", 0),
                    ("len", "usize", "len()", 0),
                    ("push", "Append element", "push()", 1),
                    ("wrapping_add", "Wrapping integer addition", "wrapping_add()", 1),
                    ("set_high", "Set GPIO pin HIGH", "set_high()", 0),
                    ("set_low", "Set GPIO pin LOW", "set_low()", 0),
                    ("toggle", "Toggle GPIO pin", "toggle()", 0),
                    ("into_output", "Configure GPIO as output", "into_output()", 0),
                    ("into_push_pull_output", "Configure GPIO as push-pull output", "into_push_pull_output()", 0),
                    ("delay_ms", "Delay milliseconds", "delay_ms()", 1),
                ]
            }
        }
    };

    for (idx, &(label, detail, insert, back)) in entries.iter().enumerate() {
        if let Some(score) = match_score(label, prefix, prefix_low) {
            let order_boost = (entries.len().saturating_sub(idx)) as i32;
            out.push(CompletionSuggestion {
                label: label.to_string(),
                detail: detail.to_string(),
                insert_text: insert.to_string(),
                kind: CompletionKind::Method,
                from_lsp: false,
                cursor_back: back,
                score: score + 115 + order_boost,
            });
        }
    }
}

fn add_path_completions(
    out: &mut Vec<CompletionSuggestion>,
    ns: &str,
    lang: ProjectLanguage,
    prefix: &str,
    prefix_low: &str,
    project_crates: &[String],
) {
    let entries: &[(&str, &str, &str, CompletionKind, usize)] = match lang {
        ProjectLanguage::Rust => match ns {
            "arduino_hal" => &[
                ("Peripherals", "MCU peripherals singleton", "Peripherals::take()", CompletionKind::Struct, 0),
                ("pins!", "Split MCU pins", "pins!()", CompletionKind::Macro, 1),
                ("default_serial!", "Default UART serial macro", "default_serial!()", CompletionKind::Macro, 1),
                ("delay_ms", "fn delay_ms(ms: u32)", "delay_ms()", CompletionKind::Function, 1),
                ("delay_us", "fn delay_us(us: u32)", "delay_us()", CompletionKind::Function, 1),
                ("entry", "AVR entry point attribute", "entry", CompletionKind::Macro, 0),
                ("Adc", "Analog-to-Digital converter", "Adc", CompletionKind::Struct, 0),
                ("I2c", "Hardware I2C peripheral", "I2c", CompletionKind::Struct, 0),
                ("Spi", "Hardware SPI peripheral", "Spi", CompletionKind::Struct, 0),
            ],
            "embedded_hal" => &[
                ("digital", "OutputPin / InputPin traits", "digital", CompletionKind::Module, 0),
                ("delay", "DelayNs trait", "delay", CompletionKind::Module, 0),
                ("i2c", "I2c blocking trait", "i2c", CompletionKind::Module, 0),
                ("spi", "SpiBus / SpiDevice traits", "spi", CompletionKind::Module, 0),
                ("pwm", "SetDutyCycle trait", "pwm", CompletionKind::Module, 0),
            ],
            "rp_pico" | "rp235x_hal" => &[
                ("entry", "Entry point macro", "entry", CompletionKind::Macro, 0),
                ("hal", "RP2040/RP2350 HAL module", "hal", CompletionKind::Module, 0),
                ("Pins", "Board GPIO pins struct", "Pins::new()", CompletionKind::Struct, 1),
                ("pac", "Peripheral Access Crate", "pac", CompletionKind::Module, 0),
            ],
            "ufmt" => &[
                ("uwriteln!", "Zero-alloc formatted write + newline", "uwriteln!()", CompletionKind::Macro, 1),
                ("uwrite!", "Zero-alloc formatted write", "uwrite!()", CompletionKind::Macro, 1),
            ],
            "defmt" => &[
                ("info!", "RTT info log", "info!()", CompletionKind::Macro, 1),
                ("warn!", "RTT warning log", "warn!()", CompletionKind::Macro, 1),
                ("error!", "RTT error log", "error!()", CompletionKind::Macro, 1),
                ("debug!", "RTT debug log", "debug!()", CompletionKind::Macro, 1),
            ],
            "rppal" => &[
                ("gpio", "Raspberry Pi Linux GPIO", "gpio::Gpio", CompletionKind::Module, 0),
                ("i2c", "Raspberry Pi Linux I2C", "i2c::I2c", CompletionKind::Module, 0),
                ("spi", "Raspberry Pi Linux SPI", "spi::Spi", CompletionKind::Module, 0),
                ("uart", "Raspberry Pi Linux UART", "uart::Uart", CompletionKind::Module, 0),
                ("pwm", "Raspberry Pi Linux PWM", "pwm::Pwm", CompletionKind::Module, 0),
            ],
            "embassy_time" => &[
                ("Timer", "Async hardware timer", "Timer::after_millis()", CompletionKind::Struct, 1),
                ("Duration", "Time duration", "Duration::from_millis()", CompletionKind::Struct, 1),
                ("Instant", "Monotonic timestamp", "Instant::now()", CompletionKind::Struct, 0),
            ],
            "std" | "core" => &[
                ("time", "Duration / Instant", "time::Duration", CompletionKind::Module, 0),
                ("thread", "OS threads & sleep", "thread::sleep()", CompletionKind::Module, 1),
                ("fmt", "Formatting traits", "fmt", CompletionKind::Module, 0),
                ("sync", "Arc / Mutex / Atomic", "sync", CompletionKind::Module, 0),
                ("mem", "Memory utilities", "mem", CompletionKind::Module, 0),
                ("ptr", "Raw pointers", "ptr", CompletionKind::Module, 0),
            ],
            _ => &[
                ("new", "Constructor", "new()", CompletionKind::Function, 1),
                ("take", "Take singleton peripheral", "take()", CompletionKind::Function, 0),
                ("default", "Default::default()", "default()", CompletionKind::Function, 0),
                ("from", "From::from()", "from()", CompletionKind::Function, 1),
            ],
        },
        ProjectLanguage::Cpp => match ns {
            "std" => &[
                ("string", "std::string", "string", CompletionKind::Struct, 0),
                ("vector", "std::vector<T>", "vector<>", CompletionKind::Struct, 1),
                ("array", "std::array<T, N>", "array<>", CompletionKind::Struct, 1),
                ("min", "std::min(a, b)", "min()", CompletionKind::Function, 1),
                ("max", "std::max(a, b)", "max()", CompletionKind::Function, 1),
                ("clamp", "std::clamp(v, lo, hi)", "clamp()", CompletionKind::Function, 1),
                ("move", "std::move(x)", "move()", CompletionKind::Function, 1),
            ],
            _ => &[],
        },
    };

    for &(label, detail, insert, kind, back) in entries {
        if let Some(score) = match_score(label, prefix, prefix_low) {
            out.push(CompletionSuggestion {
                label: label.to_string(),
                detail: detail.to_string(),
                insert_text: insert.to_string(),
                kind,
                from_lsp: false,
                cursor_back: back,
                score: score + 115,
            });
        }
    }

    if lang == ProjectLanguage::Rust && ns.is_empty() {
        for cr in project_crates {
            let ident = cr.replace('-', "_");
            if let Some(score) = match_score(&ident, prefix, prefix_low) {
                out.push(CompletionSuggestion {
                    label: ident.clone(),
                    detail: format!("crate {}", cr),
                    insert_text: ident,
                    kind: CompletionKind::Module,
                    from_lsp: false,
                    cursor_back: 0,
                    score: score + 100,
                });
            }
        }
    }
}

fn add_builtin_api(
    out: &mut Vec<CompletionSuggestion>,
    lang: ProjectLanguage,
    prefix: &str,
    prefix_low: &str,
) {
    let entries: &[(&str, &str, &str, CompletionKind, usize)] = match lang {
        ProjectLanguage::Cpp => &[
            // Arduino Digital & Analog I/O
            ("pinMode", "void pinMode(uint8_t pin, uint8_t mode)", "pinMode()", CompletionKind::Function, 1),
            ("digitalWrite", "void digitalWrite(uint8_t pin, uint8_t val)", "digitalWrite()", CompletionKind::Function, 1),
            ("digitalRead", "int digitalRead(uint8_t pin)", "digitalRead()", CompletionKind::Function, 1),
            ("analogRead", "int analogRead(uint8_t pin)", "analogRead()", CompletionKind::Function, 1),
            ("analogWrite", "void analogWrite(uint8_t pin, int val)", "analogWrite()", CompletionKind::Function, 1),
            ("analogReference", "void analogReference(uint8_t mode)", "analogReference()", CompletionKind::Function, 1),
            // Timing
            ("delay", "void delay(unsigned long ms)", "delay()", CompletionKind::Function, 1),
            ("delayMicroseconds", "void delayMicroseconds(unsigned int us)", "delayMicroseconds()", CompletionKind::Function, 1),
            ("millis", "unsigned long millis()", "millis()", CompletionKind::Function, 0),
            ("micros", "unsigned long micros()", "micros()", CompletionKind::Function, 0),
            // Interrupts & Advanced I/O
            ("attachInterrupt", "void attachInterrupt(int, void(*isr)(), int mode)", "attachInterrupt()", CompletionKind::Function, 1),
            ("detachInterrupt", "void detachInterrupt(int interrupt)", "detachInterrupt()", CompletionKind::Function, 1),
            ("digitalPinToInterrupt", "int digitalPinToInterrupt(uint8_t pin)", "digitalPinToInterrupt()", CompletionKind::Function, 1),
            ("tone", "void tone(uint8_t pin, unsigned int freq, [dur])", "tone()", CompletionKind::Function, 1),
            ("noTone", "void noTone(uint8_t pin)", "noTone()", CompletionKind::Function, 1),
            ("pulseIn", "unsigned long pulseIn(pin, state, [timeout])", "pulseIn()", CompletionKind::Function, 1),
            ("shiftOut", "void shiftOut(dataPin, clockPin, bitOrder, val)", "shiftOut()", CompletionKind::Function, 1),
            ("shiftIn", "uint8_t shiftIn(dataPin, clockPin, bitOrder)", "shiftIn()", CompletionKind::Function, 1),
            // Math & Bits
            ("map", "long map(x, in_min, in_max, out_min, out_max)", "map()", CompletionKind::Function, 1),
            ("constrain", "constrain(amt, low, high)", "constrain()", CompletionKind::Function, 1),
            ("random", "long random([min], max)", "random()", CompletionKind::Function, 1),
            ("randomSeed", "void randomSeed(unsigned long seed)", "randomSeed()", CompletionKind::Function, 1),
            ("bitRead", "bitRead(value, bit)", "bitRead()", CompletionKind::Macro, 1),
            ("bitWrite", "bitWrite(value, bit, bitvalue)", "bitWrite()", CompletionKind::Macro, 1),
            ("bitSet", "bitSet(value, bit)", "bitSet()", CompletionKind::Macro, 1),
            ("bitClear", "bitClear(value, bit)", "bitClear()", CompletionKind::Macro, 1),
            // Core Objects
            ("Serial", "HardwareSerial UART0", "Serial", CompletionKind::Variable, 0),
            ("Wire", "TwoWire I2C bus", "Wire", CompletionKind::Variable, 0),
            ("SPI", "SPIClass hardware SPI", "SPI", CompletionKind::Variable, 0),
            ("EEPROM", "EEPROMClass storage", "EEPROM", CompletionKind::Variable, 0),
            // Arduino Constants
            ("HIGH", "1 (Logic High)", "HIGH", CompletionKind::Constant, 0),
            ("LOW", "0 (Logic Low)", "LOW", CompletionKind::Constant, 0),
            ("INPUT", "Pin mode input", "INPUT", CompletionKind::Constant, 0),
            ("OUTPUT", "Pin mode output", "OUTPUT", CompletionKind::Constant, 0),
            ("INPUT_PULLUP", "Pin mode input with pull-up", "INPUT_PULLUP", CompletionKind::Constant, 0),
            ("LED_BUILTIN", "Onboard LED pin", "LED_BUILTIN", CompletionKind::Constant, 0),
            ("RISING", "Interrupt on rising edge", "RISING", CompletionKind::Constant, 0),
            ("FALLING", "Interrupt on falling edge", "FALLING", CompletionKind::Constant, 0),
            ("CHANGE", "Interrupt on any edge", "CHANGE", CompletionKind::Constant, 0),
            ("MSBFIRST", "Most significant bit first", "MSBFIRST", CompletionKind::Constant, 0),
            ("LSBFIRST", "Least significant bit first", "LSBFIRST", CompletionKind::Constant, 0),
            // Types & Keywords
            ("setup", "void setup()", "void setup() {\n  \n}", CompletionKind::Snippet, 2),
            ("loop", "void loop()", "void loop() {\n  \n}", CompletionKind::Snippet, 2),
            ("uint8_t", "unsigned 8-bit integer", "uint8_t", CompletionKind::Struct, 0),
            ("uint16_t", "unsigned 16-bit integer", "uint16_t", CompletionKind::Struct, 0),
            ("uint32_t", "unsigned 32-bit integer", "uint32_t", CompletionKind::Struct, 0),
            ("int16_t", "signed 16-bit integer", "int16_t", CompletionKind::Struct, 0),
            ("int32_t", "signed 32-bit integer", "int32_t", CompletionKind::Struct, 0),
            ("unsigned long", "32-bit unsigned integer", "unsigned long", CompletionKind::Keyword, 0),
            ("String", "Arduino String class", "String", CompletionKind::Struct, 0),
            ("const", "Constant qualifier", "const", CompletionKind::Keyword, 0),
            ("constexpr", "Compile-time constant", "constexpr", CompletionKind::Keyword, 0),
            ("nullptr", "Null pointer literal", "nullptr", CompletionKind::Keyword, 0),
            ("struct", "Struct declaration", "struct", CompletionKind::Keyword, 0),
            ("class", "Class declaration", "class", CompletionKind::Keyword, 0),
            ("return", "Return statement", "return", CompletionKind::Keyword, 0),
            ("while", "While loop", "while ()", CompletionKind::Keyword, 1),
            ("switch", "Switch statement", "switch ()", CompletionKind::Keyword, 1),
            ("#include", "Include header", "#include <>", CompletionKind::Macro, 1),
            ("#define", "Preprocessor macro", "#define ", CompletionKind::Macro, 0),
        ],
        ProjectLanguage::Rust => &[
            // Embedded Rust crates & modules
            ("arduino_hal", "Arduino AVR HAL crate", "arduino_hal", CompletionKind::Module, 0),
            ("embedded_hal", "Hardware Abstraction Layer traits", "embedded_hal", CompletionKind::Module, 0),
            ("rp_pico", "Raspberry Pi Pico BSP", "rp_pico", CompletionKind::Module, 0),
            ("rp235x_hal", "Raspberry Pi Pico 2 HAL", "rp235x_hal", CompletionKind::Module, 0),
            ("embassy_time", "Embassy async time & timers", "embassy_time", CompletionKind::Module, 0),
            ("embassy_executor", "Embassy async executor", "embassy_executor", CompletionKind::Module, 0),
            ("cortex_m", "ARM Cortex-M low-level", "cortex_m", CompletionKind::Module, 0),
            ("cortex_m_rt", "ARM Cortex-M runtime", "cortex_m_rt", CompletionKind::Module, 0),
            ("rppal", "Raspberry Pi Linux GPIO/I2C/SPI", "rppal", CompletionKind::Module, 0),
            ("panic_halt", "Halt on panic (no_std)", "panic_halt", CompletionKind::Module, 0),
            ("ufmt", "Zero-alloc uwrite/uwriteln", "ufmt", CompletionKind::Module, 0),
            ("defmt", "Efficient RTT embedded logging", "defmt", CompletionKind::Module, 0),
            // Macros
            ("println!", "Print formatted line", "println!()", CompletionKind::Macro, 1),
            ("format!", "Format String", "format!()", CompletionKind::Macro, 1),
            ("vec!", "Create Vec", "vec![]", CompletionKind::Macro, 1),
            ("uwriteln!", "ufmt::uwriteln!", "uwriteln!()", CompletionKind::Macro, 1),
            ("info!", "defmt::info!", "info!()", CompletionKind::Macro, 1),
            ("warn!", "defmt::warn!", "warn!()", CompletionKind::Macro, 1),
            ("error!", "defmt::error!", "error!()", CompletionKind::Macro, 1),
            ("todo!", "Placeholder panic", "todo!()", CompletionKind::Macro, 0),
            // Traits & Types
            ("OutputPin", "embedded_hal::digital::OutputPin", "OutputPin", CompletionKind::Struct, 0),
            ("InputPin", "embedded_hal::digital::InputPin", "InputPin", CompletionKind::Struct, 0),
            ("DelayNs", "embedded_hal::delay::DelayNs", "DelayNs", CompletionKind::Struct, 0),
            ("Option", "Option<T>", "Option<>", CompletionKind::Struct, 1),
            ("Result", "Result<T, E>", "Result<>", CompletionKind::Struct, 1),
            ("Some", "Option::Some(val)", "Some()", CompletionKind::Struct, 1),
            ("None", "Option::None", "None", CompletionKind::Constant, 0),
            ("Ok", "Result::Ok(val)", "Ok()", CompletionKind::Struct, 1),
            ("Err", "Result::Err(err)", "Err()", CompletionKind::Struct, 1),
            ("String", "Owned UTF-8 string", "String", CompletionKind::Struct, 0),
            ("Vec", "Growable array", "Vec", CompletionKind::Struct, 0),
            ("Duration", "std::time::Duration", "Duration::from_millis()", CompletionKind::Struct, 1),
            ("usize", "Pointer-sized unsigned int", "usize", CompletionKind::Struct, 0),
            ("u8", "8-bit unsigned int", "u8", CompletionKind::Struct, 0),
            ("u16", "16-bit unsigned int", "u16", CompletionKind::Struct, 0),
            ("u32", "32-bit unsigned int", "u32", CompletionKind::Struct, 0),
            ("u64", "64-bit unsigned int", "u64", CompletionKind::Struct, 0),
            ("i32", "32-bit signed int", "i32", CompletionKind::Struct, 0),
            ("f32", "32-bit float", "f32", CompletionKind::Struct, 0),
            ("bool", "Boolean", "bool", CompletionKind::Struct, 0),
            // Keywords
            ("let mut", "Mutable binding", "let mut ", CompletionKind::Keyword, 0),
            ("match", "Pattern match", "match ", CompletionKind::Keyword, 0),
            ("struct", "Struct definition", "struct ", CompletionKind::Keyword, 0),
            ("enum", "Enum definition", "enum ", CompletionKind::Keyword, 0),
            ("impl", "Implementation block", "impl ", CompletionKind::Keyword, 0),
            ("trait", "Trait definition", "trait ", CompletionKind::Keyword, 0),
            ("async fn", "Async function", "async fn ", CompletionKind::Keyword, 0),
            ("unsafe", "Unsafe block/fn", "unsafe ", CompletionKind::Keyword, 0),
            ("const", "Constant item", "const ", CompletionKind::Keyword, 0),
            ("return", "Return from function", "return ", CompletionKind::Keyword, 0),
            ("loop", "Infinite loop", "loop {\n    \n}", CompletionKind::Snippet, 2),
            ("while", "While loop", "while ", CompletionKind::Keyword, 0),
            ("pub fn", "Public function", "pub fn ", CompletionKind::Keyword, 0),
        ],
    };

    for &(label, detail, insert, kind, back) in entries {
        if let Some(score) = match_score(label, prefix, prefix_low) {
            out.push(CompletionSuggestion {
                label: label.to_string(),
                detail: detail.to_string(),
                insert_text: insert.to_string(),
                kind,
                from_lsp: false,
                cursor_back: back,
                score,
            });
        }
    }
}

fn lookup_signature(fn_name: &str, lang: ProjectLanguage) -> Option<&'static str> {
    match lang {
        ProjectLanguage::Cpp => match fn_name {
            "pinMode" => Some("void pinMode(uint8_t pin, uint8_t mode)"),
            "digitalWrite" => Some("void digitalWrite(uint8_t pin, uint8_t val)"),
            "digitalRead" => Some("int digitalRead(uint8_t pin)"),
            "analogRead" => Some("int analogRead(uint8_t pin)"),
            "analogWrite" => Some("void analogWrite(uint8_t pin, int val)"),
            "delay" => Some("void delay(unsigned long ms)"),
            "delayMicroseconds" => Some("void delayMicroseconds(unsigned int us)"),
            "begin" => Some("void Serial.begin(unsigned long baud)"),
            "print" => Some("size_t Serial.print(val, [format])"),
            "println" => Some("size_t Serial.println(val, [format])"),
            "map" => Some("long map(long x, long in_min, long in_max, long out_min, long out_max)"),
            "constrain" => Some("T constrain(T amt, T low, T high)"),
            "attachInterrupt" => Some("void attachInterrupt(uint8_t interruptNum, void (*isr)(), int mode)"),
            "tone" => Some("void tone(uint8_t pin, unsigned int freq, unsigned long duration = 0)"),
            "pulseIn" => Some("unsigned long pulseIn(uint8_t pin, uint8_t state, unsigned long timeout = 1000000)"),
            "beginTransmission" => Some("void Wire.beginTransmission(uint8_t address)"),
            "requestFrom" => Some("uint8_t Wire.requestFrom(uint8_t address, uint8_t quantity)"),
            _ => None,
        },
        ProjectLanguage::Rust => match fn_name {
            "delay_ms" => Some("fn delay_ms(&mut self, ms: u32)"),
            "delay_us" => Some("fn delay_us(&mut self, us: u32)"),
            "after_millis" => Some("fn Timer::after_millis(millis: u64) -> Timer"),
            "from_millis" => Some("fn Duration::from_millis(millis: u64) -> Duration"),
            "sleep" => Some("fn thread::sleep(dur: Duration)"),
            "set_high" => Some("fn set_high(&mut self) -> Result<(), Self::Error>"),
            "set_low" => Some("fn set_low(&mut self) -> Result<(), Self::Error>"),
            "uwriteln" => Some("macro uwriteln!(dest, fmt, args...)"),
            _ => None,
        },
    }
}

fn kind_color(kind: CompletionKind, palette: &UiPalette) -> Color32 {
    match kind {
        CompletionKind::Function | CompletionKind::Method => Color32::from_rgb(106, 176, 255),
        CompletionKind::Variable => Color32::from_rgb(142, 224, 180),
        CompletionKind::Constant => Color32::from_rgb(245, 176, 86),
        CompletionKind::Struct => Color32::from_rgb(88, 212, 198),
        CompletionKind::Keyword => Color32::from_rgb(210, 146, 250),
        CompletionKind::Macro | CompletionKind::Snippet => palette.accent,
        CompletionKind::Header | CompletionKind::Module => Color32::from_rgb(235, 198, 110),
    }
}

/// Renders the VS Code-style cursor-anchored IntelliSense popup.
/// Returns `Some(index)` if the user clicked an item.
pub fn show_completion_popup(
    ctx: &egui::Context,
    anchor: Pos2,
    palette: &UiPalette,
    items: &[CompletionSuggestion],
    selected: usize,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }

    let visible_rows = items.len().min(9);
    let row_h = 24.0_f32;
    let footer_h = 20.0_f32;
    let popup_w = 390.0_f32;
    let popup_h = visible_rows as f32 * row_h + footer_h + 12.0;

    let screen = ctx.screen_rect();
    let x = anchor.x.clamp(screen.left() + 8.0, (screen.right() - popup_w - 8.0).max(8.0));
    let y = if anchor.y + popup_h + 6.0 <= screen.bottom() - 28.0 {
        anchor.y + 4.0
    } else {
        (anchor.y - popup_h - 22.0).max(screen.top() + 44.0)
    };

    let mut clicked_idx = None;

    egui::Area::new(egui::Id::new("ferro_intellisense_popup"))
        .fixed_pos(Pos2::new(x, y))
        .constrain(false)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.bg_panel)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(7))
                .shadow(egui::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(120),
                })
                .inner_margin(egui::Margin::symmetric(6, 5))
                .show(ui, |ui| {
                    ui.set_width(popup_w - 12.0);
                    ui.spacing_mut().item_spacing.y = 1.0;

                    egui::ScrollArea::vertical()
                        .id_salt("ferro_intellisense_scroll")
                        .max_height(visible_rows as f32 * row_h + 2.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let row_w = ui.available_width();
                            for (idx, item) in items.iter().enumerate() {
                                let is_sel = idx == selected;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                                if is_sel {
                                    resp.scroll_to_me(Some(egui::Align::Center));
                                }
                                if resp.clicked() {
                                    clicked_idx = Some(idx);
                                }

                                if ui.is_rect_visible(rect) {
                                    if is_sel {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(4),
                                            palette.accent.gamma_multiply(0.22),
                                        );
                                    } else if resp.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(4),
                                            palette.border.gamma_multiply(0.35),
                                        );
                                    }

                                    // Kind badge capsule
                                    let badge_c = kind_color(item.kind, palette);
                                    let badge_rect = Rect::from_min_size(
                                        Pos2::new(rect.left() + 4.0, rect.center().y - 7.5),
                                        Vec2::new(28.0, 15.0),
                                    );
                                    ui.painter().rect_filled(
                                        badge_rect,
                                        CornerRadius::same(3),
                                        badge_c.gamma_multiply(0.18),
                                    );
                                    ui.painter().text(
                                        badge_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        item.kind.badge(),
                                        FontId::monospace(9.5),
                                        badge_c,
                                    );

                                    // Primary label
                                    ui.painter().text(
                                        Pos2::new(badge_rect.right() + 7.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        &item.label,
                                        FontId::monospace(12.5),
                                        if is_sel {
                                            palette.text_primary
                                        } else {
                                            palette.text_primary.gamma_multiply(0.9)
                                        },
                                    );

                                    // Right-aligned signature / detail (or LSP tag)
                                    let right_text = if item.detail.is_empty() && item.from_lsp {
                                        "LSP".to_string()
                                    } else if item.detail.chars().count() > 28 {
                                        let trunc: String = item.detail.chars().take(27).collect();
                                        format!("{}…", trunc)
                                    } else {
                                        item.detail.clone()
                                    };
                                    if !right_text.is_empty() {
                                        ui.painter().text(
                                            Pos2::new(rect.right() - 6.0, rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            right_text,
                                            FontId::proportional(10.5),
                                            palette.text_muted,
                                        );
                                    }
                                }
                            }
                        });

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("↑↓ · Tab / Enter · Esc")
                                .size(10.0)
                                .color(palette.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(sel) = items.get(selected) {
                                let src = if sel.from_lsp { "LSP" } else { "IntelliSense" };
                                ui.label(
                                    RichText::new(src)
                                        .size(10.0)
                                        .color(palette.accent.gamma_multiply(0.85)),
                                );
                            }
                        });
                    });
                });
        });

    clicked_idx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpp_serial_member_and_include_completions_work() {
        let code = "#include <Ar\nvoid setup() {\n  Serial.pri\n}";
        // Cursor at end of `#include <Ar`
        let (_, inc) = collect_completions(
            code,
            &[],
            12,
            ProjectLanguage::Cpp,
            &[],
            &["MFRC522.h".into()],
            &[],
            false,
        );
        assert!(inc.iter().any(|c| c.label == "Arduino.h"));

        // Cursor at end of `Serial.pri`
        let pos = code.find("Serial.pri").unwrap() + "Serial.pri".len();
        let (ctx, mem) = collect_completions(
            code,
            &[],
            pos,
            ProjectLanguage::Cpp,
            &[],
            &[],
            &[],
            false,
        );
        assert_eq!(ctx.trigger, CompletionTrigger::Member("Serial".into()));
        assert!(mem.iter().any(|c| c.label == "println"));

        let println_item = mem.iter().find(|c| c.label == "println").unwrap();
        let (updated, new_cur) = apply_completion(code, &ctx, println_item);
        assert!(updated.contains("Serial.println()"));
        assert_eq!(&updated[..new_cur].ends_with("Serial.println("), &true);
    }

    #[test]
    fn rust_path_local_symbols_and_signature_hints_work() {
        let code = "const SENSOR_PIN: u8 = 4;\nfn read_temp() -> f32 { 0.0 }\nfn main() {\n  let led = pins.d13;\n  arduino_hal::del\n  led.set_\n  read_\n}";
        let pos_path = code.find("arduino_hal::del").unwrap() + "arduino_hal::del".len();
        let (_, path_items) = collect_completions(
            code,
            &[],
            pos_path,
            ProjectLanguage::Rust,
            &[],
            &[],
            &[],
            false,
        );
        assert!(path_items.iter().any(|c| c.label == "delay_ms"));

        let pos_mem = code.find("led.set_").unwrap() + "led.set_".len();
        let (_, mem_items) = collect_completions(
            code,
            &[],
            pos_mem,
            ProjectLanguage::Rust,
            &[],
            &[],
            &[],
            false,
        );
        assert!(mem_items.iter().any(|c| c.label == "set_high"));

        let pos_local = code.find("read_").unwrap() + "read_".len();
        let (_, local_items) = collect_completions(
            code,
            &[],
            pos_local,
            ProjectLanguage::Rust,
            &[],
            &[],
            &[],
            false,
        );
        assert!(local_items.iter().any(|c| c.label == "read_temp"));

        let call_code = "void loop() { digitalWrite(LED_PIN, ";
        let hint = extract_signature_hint(call_code, call_code.chars().count(), ProjectLanguage::Cpp)
            .expect("should detect digitalWrite signature");
        assert_eq!(hint.name, "digitalWrite");
        assert_eq!(hint.active_arg, 1);
    }
}
