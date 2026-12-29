use egui::text::LayoutJob;
use egui::{Color32, FontId, TextFormat};
use ferro_core::ProjectLanguage;

#[derive(Clone, Copy)]
struct Theme {
    plain: Color32,
    keyword: Color32,
    ty: Color32,
    string: Color32,
    comment: Color32,
    number: Color32,
    macro_or_preproc: Color32,
    api: Color32,
}

const DARK_THEME: Theme = Theme {
    plain: Color32::from_rgb(220, 224, 232),
    keyword: Color32::from_rgb(207, 138, 232),
    ty: Color32::from_rgb(102, 204, 214),
    string: Color32::from_rgb(152, 212, 134),
    comment: Color32::from_rgb(112, 124, 142),
    number: Color32::from_rgb(235, 179, 108),
    macro_or_preproc: Color32::from_rgb(240, 132, 118),
    api: Color32::from_rgb(112, 178, 248),
};

pub fn highlight_code(text: &str, language: ProjectLanguage, font_size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(font_size);
    let theme = DARK_THEME;

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        // Line comment
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            append(&mut job, &text[start..i], font.clone(), theme.comment);
            continue;
        }

        // Block comment
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            append(&mut job, &text[start..i], font.clone(), theme.comment);
            continue;
        }

        // Preprocessor / Rust attribute line starting with '#'
        if bytes[i] == b'#' {
            let start = i;
            if language == ProjectLanguage::Cpp {
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
            } else {
                // Rust attribute #[...] or #![...]
                while i < len && bytes[i] != b']' && bytes[i] != b'\n' {
                    i += 1;
                }
                if i < len && bytes[i] == b']' {
                    i += 1;
                }
            }
            append(
                &mut job,
                &text[start..i],
                font.clone(),
                theme.macro_or_preproc,
            );
            continue;
        }

        // String literal
        if bytes[i] == b'"' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                if bytes[i] == b'\n' {
                    break;
                }
                i += 1;
            }
            append(&mut job, &text[start..i], font.clone(), theme.string);
            continue;
        }

        // Char literal (C++ or non-lifetime Rust char)
        if bytes[i] == b'\'' {
            let start = i;
            let mut look = i + 1;
            if look < len && bytes[look] == b'\\' {
                look += 2;
            } else {
                look += 1;
            }
            if look < len && bytes[look] == b'\'' {
                i = look + 1;
                append(&mut job, &text[start..i], font.clone(), theme.string);
                continue;
            }
        }

        // Number literal
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            append(&mut job, &text[start..i], font.clone(), theme.number);
            continue;
        }

        // Identifier / keyword / macro
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            if language == ProjectLanguage::Rust && i < len && bytes[i] == b'!' {
                i += 1;
                append(
                    &mut job,
                    &text[start..i],
                    font.clone(),
                    theme.macro_or_preproc,
                );
                continue;
            }
            let color = classify_ident(word, language, &theme);
            append(&mut job, word, font.clone(), color);
            continue;
        }

        // UTF-8 safe single char step
        let ch = text[i..].chars().next().unwrap();
        let next = i + ch.len_utf8();
        append(&mut job, &text[i..next], font.clone(), theme.plain);
        i = next;
    }

    job
}

fn append(job: &mut LayoutJob, slice: &str, font_id: FontId, color: Color32) {
    job.append(slice, 0.0, TextFormat { font_id, color, ..Default::default() });
}

fn classify_ident(word: &str, language: ProjectLanguage, theme: &Theme) -> Color32 {
    match language {
        ProjectLanguage::Rust => {
            if matches!(
                word,
                "fn" | "let"
                    | "mut"
                    | "pub"
                    | "use"
                    | "mod"
                    | "struct"
                    | "enum"
                    | "impl"
                    | "trait"
                    | "for"
                    | "while"
                    | "loop"
                    | "if"
                    | "else"
                    | "match"
                    | "return"
                    | "const"
                    | "static"
                    | "unsafe"
                    | "async"
                    | "await"
                    | "as"
                    | "in"
                    | "where"
                    | "crate"
                    | "self"
                    | "Self"
                    | "super"
                    | "type"
                    | "break"
                    | "continue"
                    | "true"
                    | "false"
            ) {
                return theme.keyword;
            }
            if matches!(
                word,
                "u8" | "u16"
                    | "u32"
                    | "u64"
                    | "u128"
                    | "usize"
                    | "i8"
                    | "i16"
                    | "i32"
                    | "i64"
                    | "i128"
                    | "isize"
                    | "f32"
                    | "f64"
                    | "bool"
                    | "char"
                    | "str"
                    | "Option"
                    | "Result"
                    | "Some"
                    | "None"
                    | "Ok"
                    | "Err"
            ) {
                return theme.ty;
            }
            if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                return theme.ty;
            }
            theme.plain
        }
        ProjectLanguage::Cpp => {
            if matches!(
                word,
                "void"
                    | "int"
                    | "unsigned"
                    | "signed"
                    | "long"
                    | "short"
                    | "float"
                    | "double"
                    | "bool"
                    | "char"
                    | "byte"
                    | "const"
                    | "static"
                    | "struct"
                    | "class"
                    | "enum"
                    | "namespace"
                    | "using"
                    | "if"
                    | "else"
                    | "for"
                    | "while"
                    | "do"
                    | "switch"
                    | "case"
                    | "default"
                    | "break"
                    | "continue"
                    | "return"
                    | "true"
                    | "false"
                    | "auto"
                    | "nullptr"
                    | "volatile"
                    | "inline"
                    | "template"
                    | "typename"
            ) {
                return theme.keyword;
            }
            if matches!(
                word,
                "uint8_t"
                    | "uint16_t"
                    | "uint32_t"
                    | "int8_t"
                    | "int16_t"
                    | "int32_t"
                    | "size_t"
                    | "String"
                    | "HIGH"
                    | "LOW"
                    | "INPUT"
                    | "OUTPUT"
                    | "INPUT_PULLUP"
                    | "LED_BUILTIN"
            ) {
                return theme.ty;
            }
            if matches!(
                word,
                "setup"
                    | "loop"
                    | "Serial"
                    | "Serial1"
                    | "pinMode"
                    | "digitalWrite"
                    | "digitalRead"
                    | "analogRead"
                    | "analogWrite"
                    | "delay"
                    | "delayMicroseconds"
                    | "millis"
                    | "micros"
            ) {
                return theme.api;
            }
            theme.plain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_rust_and_cpp_without_panicking() {
        let rust_src = r#"#![no_std]
// Привет, FerroIDE!
fn main() -> ! {
    let x: u32 = 0xFF;
    println!("Hello");
    loop {}
}"#;
        let job_rs = highlight_code(rust_src, ProjectLanguage::Rust, 14.0);
        assert_eq!(job_rs.text, rust_src);
        assert!(!job_rs.sections.is_empty());

        let cpp_src = r#"#include <Arduino.h>
void setup() {
  Serial.begin(115200);
  pinMode(LED_BUILTIN, OUTPUT);
}"#;
        let job_cpp = highlight_code(cpp_src, ProjectLanguage::Cpp, 14.0);
        assert_eq!(job_cpp.text, cpp_src);
        assert!(!job_cpp.sections.is_empty());
    }
}
