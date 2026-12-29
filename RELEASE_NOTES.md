# FerroIDE v1.0.0 ⚡🦀

**Fast native cross-platform Embedded IDE (Windows & Linux) for Arduino, Raspberry Pi, ESP32, and STM32 — supporting both Rust and C++, with a built-in AI MCP Live Bridge.**

![FerroIDE Workbench](https://raw.githubusercontent.com/Jomart02/ferro-ide/main/docs/screenshots/workbench.png)

---

## ✨ What's Included in v1.0.0

- **🔌 Automatic Hardware Discovery (Windows & Linux):**
  - Auto-detects connected **Arduino** (Uno R3/R4, Nano, Mega 2560, Leonardo, Micro, Due, MKR/Nano 33), **Raspberry Pi Pico / Pico W / Pico 2 / Debug Probe**, **Raspberry Pi Zero/3/4/5**, **ESP32/S3/C3**, and **STM32** boards by USB VID/PID + CH340/CP210x/FTDI clone detection.
  - Auto-detects **BOOTSEL UF2 drives** (`RPI-RP2`, `RP2350`) for Raspberry Pi Pico & Pico 2.
- **⚡ Dual Rust & C++ Build + Flash Engine:**
  - C++ (`.ino`/`.cpp`) via auto-discovered `arduino-cli` & `avrdude`.
  - Rust Embedded via `cargo` + `avrdude` (with automatic `avr-gcc` / `avrdude.conf` detection and **Arduino Nano Old Bootloader 57600 fallback**) / **built-in pure-Rust ELF → UF2 converter** / `probe-rs` / `espflash`.
  - Auto-releases & auto-reconnects Serial Monitor around flashing + clickable compiler diagnostics.
- **📦 Universal Library Manager + C/C++ → Rust FFI Bridge:**
  - Install from **Arduino Registry**, **`crates.io`**, **`.zip` archives**, or **Git URLs** + 1-click `#include`/`use` insertion & **Library Examples** menu.
  - 1-click **C/C++ → Rust FFI Bridge** (`c_libs/` + `build.rs` + `cc` + `src/ffi/`) and native Rust crate recommendations.
- **🤖 Built-in MCP Server + Live IDE Bridge + ConPTY/PTY Terminal:**
  - Local MCP Bridge (`http://127.0.0.1:43117/mcp`) + `ferro mcp` stdio server (15 tools & 4 live resources) so AI agents (Antigravity, Claude Code, Cursor, Codex CLI) see the exact live editor, Serial output, diagnostics, and can flash hardware.
  - Native **ConPTY (Windows) / PTY (Linux)** embedded terminal with ANSI colors and `Ctrl+C`.
- **🧠 Live C++ & Rust IntelliSense + Pro Workbench:**
  - **Cursor-anchored IntelliSense popup** (`↑↓ / Tab / Enter / Esc`) with auto-trigger on `.`, `->`, `::`, `#include <`, Arduino C++ & Embedded Rust API completions, local symbol indexing, **signature hints**, plus live **LSP (`clangd` with auto `.clangd` for Arduino + `rust-analyzer`)**.
  - **Serial Monitor**, real-time **Serial Plotter**, interactive **Pinout Viewer**, and **Raspberry Pi SSH/SCP deploy**.
  - **Clean uniform-stroke icon set**, **7 Color Themes** + custom `.json` themes + **VS Code-style Plugins (`ferro-plugin.json`)** + Command Palette (`Ctrl+Shift+P`).
  - **Auto UI Language (EN / RU)** + clean searchable multi-page Settings (`Ctrl+,`) with Apply/Save/Cancel, customizable panel visibility (with temporary reveal via search), and **22 rebindable hotkeys** (`F11` Fullscreen, `Alt+Up/Down`, `Ctrl+D`, `Ctrl+/`, `Ctrl+F/H`, `Ctrl+Shift+F`).

---

## 📦 Quick Install (No Source Code / No Rust Needed!)

### Windows (`x86_64`)
- **Direct launch:** download `ferro-ide-windows-x86_64.exe` and double-click!
- **Full install (GUI + `ferro` CLI in PATH + Desktop shortcut):**
  Download `ferro-ide-v1.0.0-windows-x86_64.zip`, extract, and run:
  ```powershell
  powershell -ExecutionPolicy Bypass -File .\install.ps1
  ```
  Or install directly with one command:
  ```powershell
  irm https://github.com/Jomart02/ferro-ide/releases/latest/download/install.ps1 | iex
  ```

### Linux (`x86_64`)
- **Direct launch:** download `ferro-ide-linux-x86_64`, run `chmod +x ferro-ide-linux-x86_64 && ./ferro-ide-linux-x86_64`.
- **Full install (`~/.local/bin` + `.desktop` launcher + `udev` rules):**
  Download `ferro-ide-v1.0.0-linux-x86_64.tar.gz`, extract, and run:
  ```bash
  ./install.sh
  ```
  Or install directly with one command:
  ```bash
  curl -fsSL https://github.com/Jomart02/ferro-ide/releases/latest/download/install.sh | bash
  ```

---

### Attached Assets
| File | Description |
|---|---|
| `ferro-ide-windows-x86_64.exe` | Standalone Windows GUI executable |
| `ferro-windows-x86_64.exe` | Standalone Windows CLI & MCP stdio server |
| `ferro-ide-v1.0.0-windows-x86_64.zip` | Complete Windows bundle (GUI + CLI + `install.ps1` + docs) |
| `ferro-ide-linux-x86_64` | Standalone Linux GUI executable |
| `ferro-linux-x86_64` | Standalone Linux CLI & MCP stdio server |
| `ferro-ide-v1.0.0-linux-x86_64.tar.gz` | Complete Linux bundle (GUI + CLI + `install.sh` + `udev` rules + docs) |
| `install.ps1` / `install.sh` / `99-ferro-ide.rules` | Standalone installer scripts & Linux USB rules |
