<div align="center">

# FerroIDE ⚡🦀

[English](README.md) | **Русский**

[![CI](https://github.com/Jomart02/ferro-ide/actions/workflows/ci.yml/badge.svg)](https://github.com/Jomart02/ferro-ide/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Jomart02/ferro-ide?label=release&color=f5823e)](https://github.com/Jomart02/ferro-ide/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-blue)]()
[![MCP](https://img.shields.io/badge/AI-MCP%20Server%20Ready-brightgreen)]()
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-lightgrey)](#лицензия)

**Быстрая кроссплатформенная нативная IDE на Rust для разработки под Arduino, Raspberry Pi, ESP32 и STM32 — одновременно на Rust и C++, с встроенным MCP-сервером для нейросетей, встроенным ELF→UF2 прошивальщиком, плагинами и темами в стиле VS Code.**

<br>

![Рабочая область FerroIDE](docs/screenshots/workbench.png)

</div>

---

## Скриншоты

| Интерактивная распиновка и менеджер библиотек | Настройки с поиском, темами и горячими клавишами |
| :---: | :---: |
| ![Распиновка FerroIDE](docs/screenshots/pinout.png) | ![Настройки FerroIDE](docs/screenshots/settings.png) |

---

## Ключевые преимущества

- **Нативная скорость и малый вес** — написана на Rust с GPU-ускоренным интерфейсом (`egui` / `eframe`), бинарник ~8.5 МБ и мгновенный запуск (~100 мс).
- **Rust и C++ в одной IDE** — полноценная работа с `.rs`, `.ino` и `.cpp` проектами, автопоиском плат и живой диагностикой ошибок.
- **Встроенный ELF → UF2 на чистом Rust** — прошивка Raspberry Pi Pico / Pico 2 в режиме `BOOTSEL` без сторонних утилит.
- **C/C++ → Rust FFI Bridge** — автоматическое подключение C/C++ библиотек к Rust-проектам (`build.rs` + `cc` + `src/ffi/`) и подсказки нативных `embedded-hal` крейтов.
- **Встроенный MCP-сервер для ИИ** — нейросети видят открытый код, Serial-вывод, ошибки и могут управлять сборкой и прошивкой в реальном времени.
- **Гибкая кастомизация** — темы `.json`, плагины `ferro-plugin.json`, настройка видимости панелей и 22 переназначаемых хоткея.

---

## Основные возможности

### 🔌 Умное автоопределение железа (Windows & Linux)
- Мгновенный фоновый поиск всех подключённых плат по **USB VID/PID**, описанию и серийному номеру (`COM*` на Windows, `/dev/ttyUSB*` / `/dev/ttyACM*` на Linux).
- Распознавание как оригинальных плат, так и клонов на **CH340 / CH9102 / CP2102 / FT232 / PL2303**.
- Автоматическое обнаружение дисков загрузчика **UF2** (`RPI-RP2`, `RP2350` с чтением `INFO_UF2.TXT`) для Raspberry Pi Pico / Pico 2 в режиме `BOOTSEL`.

### ⚡ Компиляция, прошивка и C/C++ ↔ Rust
- **C++ (Arduino):** автоматический поиск `arduino-cli` и `avrdude` (подхватывает уже установленные в Arduino IDE / `Arduino15` / `~/.arduino15` / `PATH`).
- **Rust Embedded:** `cargo build` + авто-прошивка AVR через `avrdude`/`ravedude`, RP2040/RP2350 через **встроенный чистый Rust ELF→UF2 конвертер** (или `probe-rs` / `picotool`), ESP32 через `espflash`, STM32 через `probe-rs`.
- **Авто-освобождение и авто-переподключение Serial Monitor** до и после прошивки.
- **Кликабельные ошибки компилятора (`rustc` и `gcc`/`arduino-cli`)** — переход к файлу и строке по клику.

### 📦 Универсальный менеджер библиотек + C/C++ → Rust FFI Bridge
- **C++:** поиск и установка из официального реестра Arduino, обновление индекса (`update-index`), установка из **`.zip`** и **Git URL**, вставка `#include <Header.h>` в 1 клик, меню **Примеры библиотек (`Library Examples`)**.
- **Rust:** поиск и установка крейтов с **`crates.io`**, установка из **Git URL** и **`.zip`** (распаковка в `vendor/` + path-зависимость в `Cargo.toml`), вставка `use crate::*;`.
- **Пришивание C/C++ библиотек к Rust (FFI Bridge):** кнопка **⚡** на любой Arduino C/C++ библиотеке (или импорт C/C++ `.zip` во вкладке Rust) автоматически копирует исходники в `c_libs/`, генерирует `ferro_bridge.cpp`, минимальный `Arduino.h` shim (если нужен), `build.rs` на базе `cc` и Rust-биндинги `src/ffi/<lib>.rs` — а также подсказывает нативные Rust-аналоги (`mfrc522`, `hd44780-driver`, `smart-leds`, `ssd1306`, `bme280` и др.).

### 🤖 Встроенный MCP-сервер + Live IDE Bridge + PTY-терминал
- Запущенная **FerroIDE** поднимает локальный мост (`http://127.0.0.1:43117/mcp`, `GET /state`, `GET /health`), а команда **`ferro mcp`** работает как стандартный **MCP stdio-сервер** (`2024-11-05`) для **Antigravity, Claude Code, Cursor, Codex CLI** и любых других AI-агентов.
- Нейросеть **видит в реальном времени всё то же, что и человек** (открытые вкладки, текущий код, выбранную плату/порт, живой Serial Monitor, показания Serial Plotter, ошибки компилятора/LSP) и может **редактировать код прямо в IDE, собирать, прошивать платы, слать команды в Serial и пришивать библиотеки**.
- Если GUI закрыт — `ferro mcp` автоматически работает автономно (headless) прямо с железом.
- Встроенный **PTY-терминал** (Windows **ConPTY** / Linux **PTY**) с ANSI-цветами, кнопкой `Ctrl+C` и автоматической переменной `FERRO_MCP_URL`.

### 🧠 Умная IDE и современный интерфейс
- **LSP-клиент** для `rust-analyzer` и `clangd` (`Ctrl+Space` автодополнение + живые диагностики).
- **Serial Monitor** + **Serial Plotter** (многоканальные графики с датчиков в реальном времени).
- Интерактивный **Pinout Viewer** (Arduino Uno R3, Arduino Nano, Raspberry Pi Pico / Pico 2, Raspberry Pi 40-pin GPIO).
- **Raspberry Pi Linux SBC (SSH/SCP):** загрузка, сборка и запуск Rust/C++ приложений на Raspberry Pi 3/4/5/Zero + SWD `probe-rs` RTT.
- **🌐 Автоопределение языка (RU / EN):** русский автоматически при русской локали ОС, английский для остальных, плюс ручное переключение.
- **🎨 Темы и 🧩 Плагины в стиле VS Code:** 7 тем (`Ferro Dark`, `VS Code Dark+`, `Dracula`, `Nord`, `Tokyo Night`, `Solarized Light`, `Matrix Terminal`) + импорт `.json`, 6 точек расширения (`ferro-plugin.json`) — см. [PLUGINS.md](PLUGINS.md).
- **⚙ Настройки с поиском, черновиком и кастомизацией панелей:** отдельные страницы, поиск с бейджами совпадений, «Применить / Сохранить / Отмена», настройка видимости элементов левой и нижней панелей (скрытые элементы всегда можно временно открыть через поиск `Ctrl+Shift+P`!) и переназначение всех 22 хоткеев.

---

## Поддерживаемые устройства (22+ встроенных + расширяемо плагинами)

| Семейство | Платы | Чипы | C++ / Rust |
|---|---|---|---|
| **Arduino AVR (8-bit)** | Uno R3 (оригинал и клоны CH340/CP2102/FT232), Nano, Mega 2560, Leonardo / Pro Micro, Micro, Nano Every | ATmega328P, ATmega2560, ATmega32U4, ATmega4809 | `arduino-cli` / `avr-hal` + `avrdude` |
| **Arduino 32-bit** | Uno R4 Minima / WiFi, Nano 33 IoT / BLE / RP2040 Connect, Due | Renesas RA4M1, SAMD21, nRF52840, RP2040, SAM3X8E | `arduino-cli` / `cortex-m` / `embassy` |
| **Raspberry Pi MCU** | Pico / Pico H, Pico W / WH, Pico 2 / Pico 2 W, Debug Probe | RP2040, RP2350 | `arduino-pico` / `rp-pico`, `rp235x-hal`, встроенный **ELF→UF2**, `probe-rs` |
| **Raspberry Pi Linux SBC** | Raspberry Pi Zero / Zero 2 W, Raspberry Pi 3 / 4 / 5 | ARMv6 / ARM64 Linux | SSH/SCP деплой, `g++` / `cargo` + `rppal` |
| **Совместимые** | ESP32 / ESP32-C3 / ESP32-S3, STM32 Nucleo / Blue Pill | Xtensa, RISC-V, STM32F1/F4 | `espflash`, `probe-rs`, `arduino-cli` |

---

## Установка и сборка

### Быстрая установка (без исходников и без Rust)
Скачайте готовый исполняемый файл (`ferro-ide-windows-x86_64.exe` / `ferro-ide-linux-x86_64`) или архив на странице [Releases](https://github.com/Jomart02/ferro-ide/releases), либо установите одной командой:

**Windows (PowerShell):**
```powershell
irm https://github.com/Jomart02/ferro-ide/releases/latest/download/install.ps1 | iex
```

**Linux (Bash):**
```bash
curl -fsSL https://github.com/Jomart02/ferro-ide/releases/latest/download/install.sh | bash
```

### Сборка из исходников — Windows
```powershell
git clone https://github.com/Jomart02/ferro-ide.git
cd ferro-ide

# Сборка и запуск:
cargo run --release -p ferro-ide

# Или установка в %LOCALAPPDATA%\FerroIDE + добавление `ferro` в PATH + ярлык на Рабочий стол:
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

### Сборка из исходников — Linux (Ubuntu / Debian / Fedora / Arch)

1. Установите системные пакеты для сборки графики и USB:
   ```bash
   # Ubuntu / Debian:
   sudo apt update && sudo apt install -y pkg-config libudev-dev libxkbcommon-dev \
     libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libgtk-3-dev libgl1-mesa-dev

   # Fedora:
   sudo dnf install -y pkgconf-pkg-config systemd-devel libxkbcommon-devel gtk3-devel mesa-libGL-devel

   # Arch Linux:
   sudo pacman -S --needed pkgconf systemd libxkbcommon gtk3 mesa
   ```

2. Соберите и установите (`~/.local/bin/ferro-ide`, `~/.local/bin/ferro` и `.desktop` ярлык):
   ```bash
   git clone https://github.com/Jomart02/ferro-ide.git
   cd ferro-ide
   chmod +x install.sh
   ./install.sh
   ```

3. Настройте права доступа к USB/COM-портам без `sudo`:
   ```bash
   sudo cp packaging/linux/99-ferro-ide.rules /etc/udev/rules.d/
   sudo udevadm control --reload-rules && sudo udevadm trigger
   sudo usermod -aG dialout,plugdev "$USER"   # на Arch: sudo usermod -aG uucp "$USER"
   # Перезайдите в сессию (logout / login)
   ```

---

## Подключение нейросетей (MCP)

Выведите готовый конфиг командой `ferro mcp-config` (или скопируйте кнопкой в Настройках → **AI и MCP-сервер**):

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

### Полезные команды CLI (`ferro`)
```bash
ferro scan                                      # Найти подключённые платы (COM / /dev/tty* / UF2)
ferro doctor                                    # Проверить установленные тулчейны
ferro boards                                    # Каталог поддерживаемых плат
ferro plugins                                   # Список плагинов и тем
ferro uf2 firmware.elf /media/$USER/RPI-RP2/app.uf2 --board rpi-pico
ferro bridge ./MyCppLib ./my-rust-project       # Пришить C/C++ библиотеку к Rust (FFI)
ferro monitor /dev/ttyUSB0 -b 115200            # Консольный Serial Monitor
ferro mcp                                       # Запустить MCP stdio-сервер
```

---

## Горячие клавиши (все переназначаются в Настройках → Редактор → Горячие клавиши)

| Комбинация | Действие |
|---|---|
| `F11` | Полноэкранный режим |
| `Ctrl+Shift+P` / `F1` | Палитра команд (включая поиск скрытых панелей) |
| `Ctrl+,` | Настройки |
| `Ctrl+S` | Сохранить файл |
| `Ctrl+F` / `Ctrl+H` | Поиск / Замена в файле |
| `Ctrl+Shift+F` | Поиск по всему проекту |
| `Alt+Up` / `Alt+Down` | Переместить строку вверх / вниз |
| `Ctrl+D` | Дублировать строку |
| `Ctrl+Shift+K` | Удалить строку |
| `Ctrl+/` | Закомментировать / раскомментировать строку |
| `Ctrl+Space` | Автодополнение LSP (`rust-analyzer` / `clangd`) |
| `Ctrl+R` / `Ctrl+U` | Проверить проект / Прошить плату |
| `Ctrl+B` / `Ctrl+J` / `Ctrl+~` | Левая панель / Нижняя панель / Терминал |
| `Ctrl+W` / `Ctrl+Tab` | Закрыть вкладку / Следующая вкладка |
| `Ctrl++` / `Ctrl+-` | Увеличить / уменьшить шрифт |

---

## Лицензия

Проект распространяется под двойной лицензией — на ваш выбор:

- **MIT License** ([LICENSE-MIT](LICENSE-MIT))
- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE))
