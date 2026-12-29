use crate::packages::suggest_rust_equivalent;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeReport {
    pub lib_name: String,
    pub lib_ident: String,
    pub target_dir: PathBuf,
    pub c_sources: Vec<String>,
    pub cpp_sources: Vec<String>,
    pub headers: Vec<String>,
    pub extracted_c_fns: Vec<String>,
    pub uses_arduino_h: bool,
    pub rust_equivalent: Option<String>,
    pub generated_files: Vec<PathBuf>,
}

/// Sanitize a library name like `LiquidCrystal_I2C` or `Adafruit-NeoPixel` into a valid Rust module identifier.
pub fn sanitize_ident(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "c_lib".to_string()
    } else if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("lib_{}", trimmed)
    } else {
        trimmed
    }
}

/// Unpack a `.zip` archive cleanly into `dest_dir`, stripping a single top-level wrapper folder if present.
pub fn extract_zip_archive(zip_path: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    let file = File::open(zip_path)
        .map_err(|e| format!("Failed to open zip {}: {}", zip_path.display(), e))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {}", e))?;

    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Cannot create {}: {}", dest_dir.display(), e))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Zip entry error: {}", e))?;
        let Some(rel_path) = entry.enclosed_name() else {
            continue;
        };
        let out_path = dest_dir.join(&rel_path);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
            io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
        }
    }

    // If archive extracted into a single wrapper directory (e.g. `MyLib-master/`), descend into it
    let entries: Vec<PathBuf> = std::fs::read_dir(dest_dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .collect();
    if entries.len() == 1 && entries[0].is_dir() {
        return Ok(entries[0].clone());
    }
    Ok(dest_dir.to_path_buf())
}

/// Bridge a C/C++ (or Arduino) library directory into a Rust project:
/// 1. Copies C/C++ sources & headers into `<rust_project>/c_libs/<lib_ident>/`
/// 2. Detects `#include <Arduino.h>` and creates a minimal shim if needed
/// 3. Generates `ferro_bridge.cpp` / `.c` (`extern "C"` C-ABI wrapper)
/// 4. Generates/updates `build.rs` using `cc::Build` + adds `cc = "1"` to `[build-dependencies]`
/// 5. Generates `src/ffi/<lib_ident>.rs` and `src/ffi/mod.rs` with `unsafe extern "C"` bindings.
pub fn bridge_cpp_dir_to_rust(
    lib_source_dir: &Path,
    lib_name: &str,
    rust_project_dir: &Path,
) -> Result<BridgeReport, String> {
    if !rust_project_dir.join("Cargo.toml").is_file() {
        return Err(format!(
            "Cargo.toml not found in {}. Open a Rust project folder first.",
            rust_project_dir.display()
        ));
    }

    let lib_ident = sanitize_ident(lib_name);
    let src_root = if lib_source_dir.join("src").is_dir() {
        lib_source_dir.join("src")
    } else {
        lib_source_dir.to_path_buf()
    };

    let target_dir = rust_project_dir.join("c_libs").join(&lib_ident);
    std::fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;

    let mut c_sources = Vec::new();
    let mut cpp_sources = Vec::new();
    let mut headers = Vec::new();
    let mut uses_arduino_h = false;
    let mut extracted_c_fns = Vec::new();

    copy_c_cpp_tree(
        &src_root,
        &src_root,
        &target_dir,
        &mut c_sources,
        &mut cpp_sources,
        &mut headers,
        &mut uses_arduino_h,
        &mut extracted_c_fns,
    )?;

    if headers.is_empty() && c_sources.is_empty() && cpp_sources.is_empty() {
        return Err(format!(
            "No C/C++ source or header files found in {}",
            src_root.display()
        ));
    }

    let mut generated_files = Vec::new();

    // Pick primary header
    let primary_header = headers
        .iter()
        .find(|h| {
            h.to_ascii_lowercase()
                .contains(&lib_name.to_ascii_lowercase())
        })
        .or_else(|| headers.first())
        .cloned()
        .unwrap_or_else(|| format!("{}.h", lib_name));

    // Optional minimal Arduino.h compatibility shim if the library includes <Arduino.h>
    if uses_arduino_h {
        let shim_path = target_dir.join("Arduino.h");
        if !shim_path.exists() {
            let shim = r#"// Auto-generated by FerroIDE C++->Rust FFI Bridge
// Minimal Arduino.h shim — implement the `ferro_*` hooks in Rust (avr-hal / rp-hal / embassy).
#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>

#define HIGH 1
#define LOW 0
#define INPUT 0
#define OUTPUT 1
#define INPUT_PULLUP 2

typedef uint8_t byte;
typedef bool boolean;

#ifdef __cplusplus
extern "C" {
#endif
void ferro_delay_ms(uint32_t ms);
uint32_t ferro_millis(void);
void ferro_pin_mode(uint8_t pin, uint8_t mode);
void ferro_digital_write(uint8_t pin, uint8_t val);
int ferro_digital_read(uint8_t pin);
#ifdef __cplusplus
}
#endif

static inline void delay(unsigned long ms) { ferro_delay_ms((uint32_t)ms); }
static inline unsigned long millis(void) { return (unsigned long)ferro_millis(); }
static inline void pinMode(uint8_t pin, uint8_t mode) { ferro_pin_mode(pin, mode); }
static inline void digitalWrite(uint8_t pin, uint8_t val) { ferro_digital_write(pin, val); }
static inline int digitalRead(uint8_t pin) { return ferro_digital_read(pin); }
"#;
            std::fs::write(&shim_path, shim).map_err(|e| e.to_string())?;
            generated_files.push(shim_path);
        }
    }

    // Generate C-ABI wrapper stub (`ferro_bridge.cpp` for C++, or `ferro_bridge.c` for pure C)
    let is_cpp = !cpp_sources.is_empty()
        || headers.iter().any(|h| h.ends_with(".hpp"))
        || uses_arduino_h;
    let bridge_file = target_dir.join(if is_cpp {
        "ferro_bridge.cpp"
    } else {
        "ferro_bridge.c"
    });
    let bridge_src = if is_cpp {
        format!(
            r#"// Auto-generated by FerroIDE — C ABI bridge for `{lib_name}`
#include "{primary_header}"

extern "C" {{

// Expose C++ library calls to Rust via flat C functions:
int {lib_ident}_bridge_ping(void) {{
    return 1;
}}

}}
"#
        )
    } else {
        format!(
            r#"// Auto-generated by FerroIDE — C bridge for `{lib_name}`
#include "{primary_header}"

int {lib_ident}_bridge_ping(void) {{
    return 1;
}}
"#
        )
    };
    std::fs::write(&bridge_file, bridge_src).map_err(|e| e.to_string())?;
    generated_files.push(bridge_file);

    // Ensure `cc = "1"` is in `[build-dependencies]`
    ensure_cc_build_dependency(rust_project_dir)?;

    // Generate/update unified `build.rs` that compiles ALL bridged libraries under `c_libs/*`
    let build_rs_path = write_unified_build_rs(rust_project_dir)?;
    generated_files.push(build_rs_path);

    // Generate Rust FFI binding module `src/ffi/<lib_ident>.rs` and `src/ffi/mod.rs`
    let ffi_dir = rust_project_dir.join("src").join("ffi");
    std::fs::create_dir_all(&ffi_dir).map_err(|e| e.to_string())?;

    let mut fn_decls = String::new();
    for proto in &extracted_c_fns {
        fn_decls.push_str(&format!("    // Extracted C prototype: {}\n", proto));
    }

    let rust_eq = suggest_rust_equivalent(lib_name).map(ToOwned::to_owned);
    let eq_note = rust_eq
        .as_deref()
        .map(|eq| format!("// Tip: Native Rust embedded-hal crate alternative available: `{}`\n", eq))
        .unwrap_or_default();

    let rs_binding_path = ffi_dir.join(format!("{}.rs", lib_ident));
    let rs_binding = format!(
        r#"//! Auto-generated by FerroIDE C/C++ -> Rust FFI Bridge for `{lib_name}`
{eq_note}//! Sources: `c_libs/{lib_ident}/` (compiled automatically by `build.rs` via `cc`).

#[allow(dead_code)]
extern "C" {{
    pub fn {lib_ident}_bridge_ping() -> core::ffi::c_int;
{fn_decls}}}

/// Safe wrapper verifying that the C/C++ library linked into Rust successfully.
#[allow(dead_code)]
pub fn is_linked() -> bool {{
    unsafe {{ {lib_ident}_bridge_ping() == 1 }}
}}
"#
    );
    std::fs::write(&rs_binding_path, rs_binding).map_err(|e| e.to_string())?;
    generated_files.push(rs_binding_path);

    let mod_rs_path = update_ffi_mod_rs(&ffi_dir, &lib_ident)?;
    generated_files.push(mod_rs_path);

    Ok(BridgeReport {
        lib_name: lib_name.to_string(),
        lib_ident,
        target_dir,
        c_sources,
        cpp_sources,
        headers,
        extracted_c_fns,
        uses_arduino_h,
        rust_equivalent: rust_eq,
        generated_files,
    })
}

/// Unpack a C/C++ `.zip` archive and bridge it straight into a Rust project.
pub fn bridge_cpp_zip_to_rust(
    zip_path: &Path,
    rust_project_dir: &Path,
) -> Result<BridgeReport, String> {
    let lib_name = zip_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("c_lib")
        .to_string();
    let tmp_dir = std::env::temp_dir().join(format!("ferro_zip_bridge_{}", sanitize_ident(&lib_name)));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let root = extract_zip_archive(zip_path, &tmp_dir)?;
    let report = bridge_cpp_dir_to_rust(&root, &lib_name, rust_project_dir);
    let _ = std::fs::remove_dir_all(&tmp_dir);
    report
}

#[allow(clippy::too_many_arguments)]
fn copy_c_cpp_tree(
    root: &Path,
    current: &Path,
    dest_root: &Path,
    c_sources: &mut Vec<String>,
    cpp_sources: &mut Vec<String>,
    headers: &mut Vec<String>,
    uses_arduino_h: &mut bool,
    extracted_c_fns: &mut Vec<String>,
) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(current) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.eq_ignore_ascii_case("examples")
            || name_str.eq_ignore_ascii_case("tests")
            || name_str.starts_with('.')
        {
            continue;
        }
        if p.is_dir() {
            copy_c_cpp_tree(
                root,
                &p,
                dest_root,
                c_sources,
                cpp_sources,
                headers,
                uses_arduino_h,
                extracted_c_fns,
            )?;
        } else {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase());
            let is_source = matches!(
                ext.as_deref(),
                Some("c") | Some("cpp") | Some("cc") | Some("cxx") | Some("h") | Some("hpp")
            );
            if !is_source {
                continue;
            }
            let rel = p.strip_prefix(root).unwrap_or(&p);
            let rel_str = rel.display().to_string().replace('\\', "/");
            let dest = dest_root.join(rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::copy(&p, &dest).map_err(|e| e.to_string())?;

            if let Ok(text) = std::fs::read_to_string(&p) {
                if text.contains("<Arduino.h>") || text.contains("\"Arduino.h\"") {
                    *uses_arduino_h = true;
                }
                if matches!(ext.as_deref(), Some("h") | Some("hpp")) {
                    extract_simple_c_prototypes(&text, extracted_c_fns);
                }
            }

            match ext.as_deref() {
                Some("c") => c_sources.push(rel_str),
                Some("cpp") | Some("cc") | Some("cxx") => cpp_sources.push(rel_str),
                Some("h") | Some("hpp") => headers.push(rel_str),
                _ => {}
            }
        }
    }
    Ok(())
}

fn extract_simple_c_prototypes(header_text: &str, out: &mut Vec<String>) {
    for line in header_text.lines() {
        let t = line.trim();
        if t.starts_with("//") || t.starts_with('#') || t.starts_with('*') || !t.ends_with(';') {
            continue;
        }
        if t.contains('(')
            && t.contains(')')
            && !t.contains("class ")
            && !t.contains("typedef ")
            && !t.contains("::")
            && (t.starts_with("void ")
                || t.starts_with("int ")
                || t.starts_with("uint")
                || t.starts_with("int8")
                || t.starts_with("int16")
                || t.starts_with("int32")
                || t.starts_with("float ")
                || t.starts_with("double ")
                || t.starts_with("bool "))
            && out.len() < 30
        {
            out.push(t.to_string());
        }
    }
}

fn ensure_cc_build_dependency(rust_project_dir: &Path) -> Result<(), String> {
    let toml_path = rust_project_dir.join("Cargo.toml");
    let mut content = std::fs::read_to_string(&toml_path).map_err(|e| e.to_string())?;
    if !content.contains("[build-dependencies]") {
        content.push_str("\n[build-dependencies]\ncc = \"1\"\n");
        std::fs::write(&toml_path, content).map_err(|e| e.to_string())?;
    } else if !content.contains("cc =") {
        content = content.replacen(
            "[build-dependencies]\n",
            "[build-dependencies]\ncc = \"1\"\n",
            1,
        );
        std::fs::write(&toml_path, content).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_unified_build_rs(rust_project_dir: &Path) -> Result<PathBuf, String> {
    let build_rs = rust_project_dir.join("build.rs");
    let script = r#"// Auto-generated by FerroIDE — compiles all bridged C/C++ libraries in `c_libs/*`
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=c_libs");
    let c_libs_dir = Path::new("c_libs");
    if !c_libs_dir.is_dir() {
        return;
    }

    let Ok(entries) = std::fs::read_dir(c_libs_dir) else {
        return;
    };

    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let lib_name = entry.file_name().to_string_lossy().into_owned();
        let mut c_files = Vec::new();
        let mut cpp_files = Vec::new();
        collect_sources(&dir, &mut c_files, &mut cpp_files);

        if !c_files.is_empty() {
            let mut b = cc::Build::new();
            b.include(&dir).files(&c_files).warnings(false);
            b.compile(&format!("ferro_{}_c", lib_name));
        }
        if !cpp_files.is_empty() {
            let mut b = cc::Build::new();
            b.cpp(true)
                .include(&dir)
                .files(&cpp_files)
                .flag_if_supported("-fno-exceptions")
                .flag_if_supported("-fno-rtti")
                .warnings(false);
            b.compile(&format!("ferro_{}_cpp", lib_name));
        }
    }
}

fn collect_sources(dir: &Path, c_files: &mut Vec<std::path::PathBuf>, cpp_files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return; };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_sources(&p, c_files, cpp_files);
        } else if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
            match ext.to_ascii_lowercase().as_str() {
                "c" => c_files.push(p),
                "cpp" | "cc" | "cxx" => cpp_files.push(p),
                _ => {}
            }
        }
    }
}
"#;
    std::fs::write(&build_rs, script).map_err(|e| e.to_string())?;
    Ok(build_rs)
}

fn update_ffi_mod_rs(ffi_dir: &Path, lib_ident: &str) -> Result<PathBuf, String> {
    let mod_path = ffi_dir.join("mod.rs");
    let mut content = std::fs::read_to_string(&mod_path).unwrap_or_default();
    let decl = format!("pub mod {};", lib_ident);
    if !content.contains(&decl) {
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(&decl);
        content.push('\n');
        std::fs::write(&mod_path, content).map_err(|e| e.to_string())?;
    }
    Ok(mod_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridges_c_library_into_rust_project() {
        let base = std::env::temp_dir().join("ferro_ffi_bridge_test");
        let _ = std::fs::remove_dir_all(&base);
        let c_lib = base.join("my_sensor");
        let rust_proj = base.join("rust_app");
        std::fs::create_dir_all(&c_lib).unwrap();
        std::fs::create_dir_all(rust_proj.join("src")).unwrap();

        std::fs::write(
            c_lib.join("my_sensor.h"),
            "#pragma once\nint sensor_read_raw(int ch);\n",
        )
        .unwrap();
        std::fs::write(
            c_lib.join("my_sensor.c"),
            "#include \"my_sensor.h\"\nint sensor_read_raw(int ch) { return ch * 10; }\n",
        )
        .unwrap();
        std::fs::write(
            rust_proj.join("Cargo.toml"),
            "[package]\nname = \"rust_app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
        )
        .unwrap();

        let report = bridge_cpp_dir_to_rust(&c_lib, "My-Sensor", &rust_proj).expect("bridge ok");
        assert_eq!(report.lib_ident, "my_sensor");
        assert!(!report.uses_arduino_h);
        assert_eq!(report.extracted_c_fns.len(), 1);
        assert!(rust_proj.join("build.rs").is_file());
        assert!(rust_proj.join("src/ffi/my_sensor.rs").is_file());
        assert!(rust_proj.join("src/ffi/mod.rs").is_file());
        let toml = std::fs::read_to_string(rust_proj.join("Cargo.toml")).unwrap();
        assert!(toml.contains("[build-dependencies]"));
        assert!(toml.contains("cc = \"1\""));

        let _ = std::fs::remove_dir_all(&base);
    }
}
