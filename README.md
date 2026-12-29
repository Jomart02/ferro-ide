# FerroIDE ⚡🦀

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-blue)]()
[![MCP](https://img.shields.io/badge/AI-MCP%20Server%20Ready-brightgreen)]()
[![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-lightgrey)](#лицензия--license)

**Быстрая кроссплатформенная нативная IDE на Rust для разработки под Arduino, Raspberry Pi, ESP32 и STM32 — одновременно на Rust и C++, с встроенным MCP-сервером для нейросетей, плагинами и темами в стиле VS Code.**

*Fast native cross-platform Embedded IDE (Windows & Linux) for Arduino, Raspberry Pi, ESP32, and STM32 — first-class Rust & C++ support, built-in AI MCP Live Bridge, pure-Rust ELF-to-UF2 flasher, and VS Code-style themes & plugins.*

---

## Почему FerroIDE?

| Параметр | Официальная Arduino IDE 2 | **FerroIDE** |
|---|---|---|
| Движок интерфейса | Electron / Chromium | **Нативный Rust + GPU (`egui`/`eframe`)** |
| Размер бинарника | ~600+ МБ | **~8.5 МБ** (один файл) |
| Скорость запуска | Несколько секунд | **Мгновенно (~100 мс)**, сканеры в фоне |
| Языки программирования | Только C++ (`.ino`) | **Rust + C++ (`.rs`, `.ino`, `.cpp`)** |
| C/C++ библиотеки в Rust | — | **Авто-мост FFI (`build.rs` + `cc` + `src/ffi/`) + подсказки Rust-аналогов** |
| Raspberry Pi Pico / Pico 2 | Через сторонние ядра | **Встроенный чистый Rust ELF → UF2 конвертер + авто-поиск дисков `RPI-RP2`/`RP2350`** |
| Работа с ИИ / нейросетями | Нет | **Встроенный MCP-сервер + Live IDE Bridge** (ИИ видит код, Serial, ошибки и может прошивать платы!) |
| Расширяемость | Ограничена | **Темы `.json`, плагины `ferro-plugin.json`, настраиваемые панели и 22 хоткея** |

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
- **⚙ Настройки с поиском, черновиком и кастомизацией панелей:** отдельные страницы, поиск с бейджами совпадений, «Применить / Сохранить / Отмена», настройка видимости элементов левой и нижней панелей (скрытые элементы всегда можно временно открыть через поиск `Ctrl+Shift+P`!).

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

### Требования
- [Rust toolchain](https://rustup.rs/) (stable 1.82+)
- Для C++ / Arduino: `arduino-cli` (или установленная Arduino IDE — FerroIDE найдёт `arduino-cli` и `avrdude` автоматически)

### Windows
```powershell
git clone https://github.com/<your-username>/ferro-ide.git
cd ferro-ide

# Сборка и запуск:
cargo run --release -p ferro-ide

# Или установка в %LOCALAPPDATA%\FerroIDE + добавление `ferro` в PATH + ярлык на Рабочий стол:
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

### Linux (Ubuntu / Debian / Fedora / Arch)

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

2. Соберите и установите (добавит `ferro-ide`, `ferro` в `~/.local/bin` и создаст `.desktop` ярлык):
   ```bash
   git clone https://github.com/<your-username>/ferro-ide.git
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

## Архитектура репозитория

```text
ferro-ide/
├── Cargo.toml                         # Cargo workspace
├── README.md                          # Документация проекта
├── PLUGINS.md                         # Гайд по созданию плагинов и тем
├── install.ps1 / install.sh           # Установщики для Windows и Linux
├── packaging/linux/99-ferro-ide.rules # Linux udev правила для Arduino / Pico / ESP32 / STM32
├── .github/workflows/ci.yml           # CI сборка и тесты (Windows + Linux)
└── crates/
    ├── ferro-core/                    # Ядро: платы, USB/UF2, тулчейны, сборка, ELF→UF2, FFI-мост, MCP, LSP, ConPTY/PTY, i18n, плагины
    ├── ferro-cli/                     # CLI-утилита `ferro` + MCP stdio-сервер
    └── ferro-ide/                     # Нативный GPU-ускоренный GUI на Rust + egui/eframe
```

---

## Лицензия / License

Проект распространяется под двойной лицензией — на ваш выбор:

- **MIT License** ([LICENSE-MIT](LICENSE-MIT))
- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE))

Это стандартная лицензия экосистемы Rust: код полностью открыт для личного, образовательного и коммерческого использования, защищает участников патентной оговоркой Apache-2.0 и совместим со всеми крейтами `crates.io`.
