<div align="center">

# FerroIDE ⚡🦀

**English** | [Русский](README.ru.md)

[![CI](https://github.com/Jomart02/ferro-ide/actions/workflows/ci.yml/badge.svg)](https://github.com/Jomart02/ferro-ide/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Jomart02/ferro-ide?label=release&color=f5823e)](https://github.com/Jomart02/ferro-ide/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-blue)]()
[![MCP](https://img.shields.io/badge/AI-MCP%20Server%20Ready-brightgreen)]()
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-lightgrey)](#license)

**A blazing-fast native cross-platform IDE written in Rust for Arduino, Raspberry Pi, ESP32, and STM32 — supporting both Rust and C++, with a built-in AI MCP Live Bridge, pure-Rust ELF-to-UF2 flashing, and VS Code-style themes & plugins.**

<br>

![FerroIDE Workbench](docs/screenshots/workbench.png)

</div>

---

## Screenshots

| Interactive Pinout Viewer & Library Manager | Searchable Multi-Page Settings & Hotkeys |
| :---: | :---: |
| ![FerroIDE Pinout Viewer](docs/screenshots/pinout.png) | ![FerroIDE Settings](docs/screenshots/settings.png) |

---

## Highlights

- **Native & Lightweight** — written in Rust with GPU-accelerated `egui` / `eframe` (~8.5 MB executable, ~100 ms cold startup).
- **First-Class Rust & C++** — write `.rs`, `.ino`, and `.cpp` projects side by side with full hardware detection and live diagnostics.
- **Built-in Pure-Rust ELF → UF2** — flash Raspberry Pi Pico / Pico 2 directly in `BOOTSEL` mode with zero external tools.
- **C/C++ → Rust FFI Bridge** — attach C/C++ libraries to Rust projects automatically (`build.rs` + `cc` + `src/ffi/`) with native `embedded-hal` crate hints.
- **AI-Ready via MCP** — built-in Model Context Protocol server + Live IDE Bridge lets AI agents inspect code, Serial logs, diagnostics, and flash boards in real time.
- **Extensible Workbench** — `.json` color themes, `ferro-plugin.json` extensions, configurable panels, and 22 rebindable shortcuts.

---

## Key Features

### 🔌 Instant Hardware Auto-Detection (Windows & Linux)
- Background scanner detects connected boards by **USB VID/PID**, vendor string, and serial number (`COM*` on Windows, `/dev/ttyUSB*` / `/dev/ttyACM*` on Linux).
- Recognizes both official boards and common USB-UART clone bridges (**CH340 / CH9102 / CP2102 / FT232 / PL2303**).
- Auto-detects **UF2 bootloader drives** (`RPI-RP2`, `RP2350` via `INFO_UF2.TXT`) for Raspberry Pi Pico & Pico 2 in `BOOTSEL` mode.

### ⚡ Unified Build, Flash & Diagnostics
- **C++ / Arduino:** auto-discovers existing `arduino-cli` and `avrdude` installations (including the ones bundled inside Arduino IDE / `Arduino15` / `~/.arduino15`).
- **Rust Embedded:** builds via `cargo` and flashes AVR via `avrdude`/`ravedude`, RP2040/RP2350 via **built-in pure-Rust ELF→UF2** (or `probe-rs` / `picotool`), ESP32 via `espflash`, and STM32 via `probe-rs`.
- **Auto-release & auto-reconnect Serial Monitor** around flashing.
- **Clickable compiler diagnostics** (`rustc` and `gcc`/`arduino-cli`) that jump straight to the offending file and line.

### 📦 Universal Library Manager & C/C++ → Rust FFI Bridge
- **C++ (Arduino):** search & install from the official Arduino registry, update index, install from **`.zip`** archives or **Git URLs**, 1-click `#include <Header.h>` insertion, and **Library Examples** menu.
- **Rust (Crates):** search & add crates from **`crates.io`**, install from **Git URLs** or **`.zip`** archives (unpacked into `vendor/` as a path dependency), 1-click `use crate::*;` insertion.
- **C/C++ → Rust FFI Bridge:** click **⚡** on any installed C/C++ library (or drop a C/C++ `.zip` in the Rust tab) to automatically copy sources to `c_libs/`, generate `ferro_bridge.cpp`, a minimal `Arduino.h` shim (when needed), `build.rs` using `cc`, and `src/ffi/<lib>.rs` bindings — plus 1-click suggestions for native pure-Rust `embedded-hal` equivalents (`mfrc522`, `hd44780-driver`, `smart-leds`, `ssd1306`, `bme280`, etc.).

### 🤖 Built-in AI MCP Server + Live IDE Bridge + PTY Terminal
- Running **FerroIDE** starts a local **MCP Live Bridge** (`http://127.0.0.1:43117/mcp`, `GET /state`, `GET /health`), while **`ferro mcp`** runs a standard **MCP stdio server** (`2024-11-05`) for **Antigravity, Claude Code, Cursor, Codex CLI**, and other AI agents.
- AI agents share the **exact live context** the human sees (open tabs, unsaved code edits, selected board/port, live Serial Monitor output, Serial Plotter readings, compiler/LSP errors) and can **edit code live in the editor, compile, flash, send Serial commands, and bridge libraries**.
- When the GUI is closed, `ferro mcp` seamlessly runs standalone in headless mode against hardware.
- Built-in **PTY Terminal** (Windows **ConPTY** / Linux **PTY**) with full ANSI colors, `Ctrl+C` interrupt, and `FERRO_MCP_URL` pre-configured.

### 🧠 Smart Workbench, Themes, Plugins & Settings
- **LSP Client** for `rust-analyzer` and `clangd` (`Ctrl+Space` autocomplete + live diagnostics).
- **Serial Monitor** + real-time multi-channel **Serial Plotter**.
- Interactive **Pinout Viewer** (Arduino Uno R3, Arduino Nano, Raspberry Pi Pico / Pico 2, Raspberry Pi 40-pin GPIO).
- **Raspberry Pi Linux SBC (SSH/SCP):** deploy, build, and run Rust/C++ apps on Raspberry Pi 3/4/5/Zero + SWD `probe-rs` RTT.
- **Auto Language Detection (EN / RU):** automatically uses Russian on RU system locales and English on all others, with manual override.
- **VS Code-style Themes & Plugins:** 7 built-in themes + `.json` theme import + `ferro-plugin.json` contribution points (`themes`, `boards`, `templates`, `commands`, `snippets`, `hooks`) — see [PLUGINS.md](PLUGINS.md).
- **Searchable Multi-Page Settings (`Ctrl+,`):** draft session with Apply / Save / Cancel, edited indicators, customizable panel visibility (hidden panels remain reachable anytime via `Ctrl+Shift+P` and appear temporarily in place until you switch away!), and full **Keybindings Recorder**.

---

## Supported Hardware (22+ Built-in + Extensible via Plugins)

| Family | Boards | MCUs | C++ / Rust |
|---|---|---|---|
| **Arduino AVR (8-bit)** | Uno R3 (official & CH340/CP2102/FT232 clones), Nano, Mega 2560, Leonardo / Pro Micro, Micro, Nano Every | ATmega328P, ATmega2560, ATmega32U4, ATmega4809 | `arduino-cli` / `avr-hal` + `avrdude` |
| **Arduino 32-bit** | Uno R4 Minima / WiFi, Nano 33 IoT / BLE / RP2040 Connect, Due | Renesas RA4M1, SAMD21, nRF52840, RP2040, SAM3X8E | `arduino-cli` / `cortex-m` / `embassy` |
| **Raspberry Pi MCU** | Pico / Pico H, Pico W / WH, Pico 2 / Pico 2 W, Debug Probe | RP2040, RP2350 | `arduino-pico` / `rp-pico`, `rp235x-hal`, built-in **ELF→UF2**, `probe-rs` |
| **Raspberry Pi Linux SBC** | Raspberry Pi Zero / Zero 2 W, Raspberry Pi 3 / 4 / 5 | ARMv6 / ARM64 Linux | SSH/SCP deploy, `g++` / `cargo` + `rppal` |
| **Compatible Boards** | ESP32 / ESP32-C3 / ESP32-S3, STM32 Nucleo / Blue Pill | Xtensa, RISC-V, STM32F1/F4 | `espflash`, `probe-rs`, `arduino-cli` |

---

## Installation

### Quick Install (No Source Code / No Rust Required)
Download standalone executables (`ferro-ide-windows-x86_64.exe` / `ferro-ide-linux-x86_64`) or full bundles from the [Releases page](https://github.com/Jomart02/ferro-ide/releases), or install in one command:

**Windows (PowerShell):**
```powershell
irm https://github.com/Jomart02/ferro-ide/releases/latest/download/install.ps1 | iex
```

**Linux (Bash):**
```bash
curl -fsSL https://github.com/Jomart02/ferro-ide/releases/latest/download/install.sh | bash
```

### Build from Source — Windows
```powershell
git clone https://github.com/Jomart02/ferro-ide.git
cd ferro-ide

# Run directly in release mode:
cargo run --release -p ferro-ide

# Or install to %LOCALAPPDATA%\FerroIDE, add `ferro` to User PATH, and create Desktop shortcut:
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

### Build from Source — Linux (Ubuntu / Debian / Fedora / Arch)

1. Install native GUI & USB development libraries:
   ```bash
   # Ubuntu / Debian:
   sudo apt update && sudo apt install -y pkg-config libudev-dev libxkbcommon-dev \
     libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libgtk-3-dev libgl1-mesa-dev

   # Fedora:
   sudo dnf install -y pkgconf-pkg-config systemd-devel libxkbcommon-devel gtk3-devel mesa-libGL-devel

   # Arch Linux:
   sudo pacman -S --needed pkgconf systemd libxkbcommon gtk3 mesa
   ```

2. Build & install (`~/.local/bin/ferro-ide`, `~/.local/bin/ferro`, and `.desktop` launcher):
   ```bash
   git clone https://github.com/Jomart02/ferro-ide.git
   cd ferro-ide
   chmod +x install.sh
   ./install.sh
   ```

3. Grant non-root USB Serial & Bootloader permissions:
   ```bash
   sudo cp packaging/linux/99-ferro-ide.rules /etc/udev/rules.d/
   sudo udevadm control --reload-rules && sudo udevadm trigger
   sudo usermod -aG dialout,plugdev "$USER"   # Arch Linux: sudo usermod -aG uucp "$USER"
   # Log out and back in for group membership to take effect
   ```

---

## Connecting AI Agents via MCP

Print a ready-to-paste client configuration with `ferro mcp-config` (or copy it in **Settings → AI & MCP Server**):

```json
{
  "mcpServers": {
    "ferro-ide": {
      "command": "ferro",
      "args": ["mcp", "--bridge-port", "43117"],
      "env": { "FERRO_MCP_PORT": "43117" }
    }
  }
}
```

### CLI Commands (`ferro`)
```bash
ferro scan                                      # Detect connected boards (COM / /dev/tty* / UF2)
ferro doctor                                    # Check installed embedded toolchains
ferro boards                                    # List supported boards (built-in + plugins)
ferro plugins                                   # List loaded plugins and themes
ferro uf2 firmware.elf /media/$USER/RPI-RP2/app.uf2 --board rpi-pico
ferro bridge ./MyCppLib ./my-rust-project       # Bridge a C/C++ library into Rust (FFI)
ferro monitor /dev/ttyUSB0 -b 115200            # Interactive Serial Monitor
ferro mcp                                       # Start MCP stdio server
```

---

## Default Keyboard Shortcuts (All Rebindable in Settings → Editor → Keybindings)

| Shortcut | Action |
|---|---|
| `F11` | Toggle Fullscreen |
| `Ctrl+Shift+P` / `F1` | Command Palette (also finds hidden panels) |
| `Ctrl+,` | Open Settings |
| `Ctrl+S` | Save File |
| `Ctrl+F` / `Ctrl+H` | Find / Replace in File |
| `Ctrl+Shift+F` | Find in Project |
| `Alt+Up` / `Alt+Down` | Move Current Line Up / Down |
| `Ctrl+D` | Duplicate Current Line |
| `Ctrl+Shift+K` | Delete Current Line |
| `Ctrl+/` | Toggle Line Comment (`// `) |
| `Ctrl+Space` | Trigger LSP Autocomplete |
| `Ctrl+R` / `Ctrl+U` | Verify / Upload Firmware |
| `Ctrl+B` / `Ctrl+J` / `Ctrl+~` | Toggle Left Sidebar / Bottom Dock / Terminal |
| `Ctrl+W` / `Ctrl+Tab` | Close Tab / Next Tab |
| `Ctrl++` / `Ctrl+-` | Zoom Editor In / Out |

---

## Repository Structure

```text
ferro-ide/
├── Cargo.toml                         # Cargo workspace
├── README.md                          # English documentation (default)
├── README.ru.md                       # Russian documentation
├── PLUGINS.md                         # Plugin & Theme authoring guide
├── install.ps1 / install.sh           # Windows & Linux installers
├── packaging/linux/99-ferro-ide.rules # Linux udev rules for Arduino / Pico / ESP32 / STM32
├── .github/workflows/ci.yml           # Cross-platform CI (Windows + Linux)
├── .github/workflows/release.yml      # Automated GitHub Release builder (tags v*)
└── crates/
    ├── ferro-core/                    # Core: boards, USB/UF2, toolchains, builder, ELF→UF2, FFI bridge, MCP, LSP, PTY, i18n, plugins
    ├── ferro-cli/                     # `ferro` CLI + MCP stdio server
    └── ferro-ide/                     # Native GPU-accelerated GUI (Rust + egui/eframe)
```

---

## License

Dual-licensed under either of:

- **MIT License** ([LICENSE-MIT](LICENSE-MIT))
- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE))

at your option.
