# FerroIDE ⚡🦀

**Быстрая нативная IDE для разработки под Arduino, Raspberry Pi и другие микроконтроллеры на Rust и C++ — с поддержкой плагинов и тем в стиле VS Code и автоопределением языка (Русский / English).**

В отличие от официальной Arduino IDE 2 (построенной на Electron/Chromium и потребляющей сотни мегабайт ОЗУ), **FerroIDE** написана целиком на **Rust** с GPU-ускоренным интерфейсом (`egui`/`eframe`). Она запускается мгновенно, автоматически находит подключённые платы, COM-порты и UF2-диски, умеет собирать и прошивать проекты на **Rust** и **C++**, управлять библиотеками (`crates.io` и `arduino-cli`), рисовать графики с датчиков и расширяться пользовательскими плагинами и темами.

---

## Варианты названия проекта

| Вариант | Идея / Смысл |
|---|---|
| **FerroIDE** *(выбрано)* | От *Ferrum* (железо / embedded) + Rust (окись железа). Подходит и для Rust, и для C++. |
| **OxideMCU** | Игра слов: Rust = Oxide + MCU. |
| **SparkForge** | «Кузница прошивок» — акцент на скорости сборки. |
| **VoltStudio** | Нейтральное инженерное название. |
| **Rustino** | Прямое слияние Rust + Arduino. |

---

## Все возможности (v1.0 — все 6 этапов реализованы)

- **🌐 Автоматический выбор языка (RU / EN):**
  - Если язык системы русский (`ru`, `ru-RU`) — интерфейс автоматически запускается на русском.
  - Для английского и любых других языков — автоматически выбирается английский.
  - В любой момент можно переключить язык вручную в верхней панели (`Авто` / `Русский` / `English`).
- **🎨 Темы и 🧩 Плагины в стиле VS Code (подробнее в [PLUGINS.md](PLUGINS.md)):**
  - 6 встроенных тем (**Ferro Dark**, **VS Code Dark+**, **Dracula**, **Nord**, **Tokyo Night**, **Solarized Light**) + плагинная тема **Matrix Terminal** + импорт пользовательских `.json` тем.
  - **Палитра команд (`Ctrl+Shift+P` / `F1`)** — быстрый доступ к сборке, прошивке, темам, сниппетам и командам плагинов.
  - 6 точек расширения (`ferro-plugin.json`): `themes`, `boards`, `templates`, `commands` (с переменными `${projectDir}`, `${file}`, `${port}`, `${board}`, `${fqbn}`), `snippets` и `hooks` (`pre_build`, `post_build`, `pre_flash`, `post_flash`).
- **🔌 Мгновенное автоопределение устройств:**
  - Фоновое сканирование COM-портов с определением плат по USB VID/PID, распознаванием клонов (`CH340`, `CP2102`, `FT232`, `PL2303`, `CH9102`) и обнаружением **UF2-дисков (`RPI-RP2`, `RP2350`)** в режиме BOOTSEL.
- **⚡ Компиляция и прошивка (Rust + C++):**
  - **C++ / Arduino:** через автообнаруженный `arduino-cli` (автоматически находит уже установленный внутри Arduino IDE!).
  - **Rust AVR (Arduino Uno/Nano/Mega/Leonardo):** сборка через `cargo` + прошивка через `avrdude` / `ravedude`.
  - **Rust Raspberry Pi Pico / Pico 2 (RP2040 / RP2350):** встроенный **чистый Rust ELF → UF2 конвертер** с авто-копированием на диск `RPI-RP2`/`RP2350`, плюс поддержка `probe-rs` и `picotool`!
  - **Авто-освобождение и авто-переподключение Serial Monitor** до и после прошивки.
  - Парсер ошибок компилятора (`rustc` и `gcc`/`arduino-cli`) с переходом к строке по клику.
- **📦 Двойной менеджер библиотек и установка тулчейнов в 1 клик:**
  - Поиск/установка/удаление C++ библиотек и ядер через `arduino-cli`.
  - Поиск крейтов на `crates.io` и добавление/удаление в `Cargo.toml` (`cargo add`/`cargo remove`).
  - Установка недостающих `rustup target`, `rust-analyzer`, `probe-rs`, `elf2uf2-rs`, `ravedude`, `espflash` и ядер Arduino прямо из панели тулчейнов.
- **🧠 Умная IDE (LSP, Serial Plotter, Pinout):**
  - Встроенный JSON-RPC LSP-клиент для **`rust-analyzer`** и **`clangd`** (`Ctrl+Space` автодополнение + живые диагностики).
  - **Serial Monitor** + **Serial Plotter** (графики нескольких каналов с датчиков в реальном времени).
  - Интерактивный **Pinout Viewer** (Arduino Uno R3, Arduino Nano, Raspberry Pi Pico / Pico 2, Raspberry Pi 40-pin GPIO).
- **🤖 Встроенный MCP-сервер + Live IDE Bridge + Встроенный Терминал для ИИ:**
  - Запущенная **FerroIDE** автоматически поднимает локальный MCP-мост (`http://127.0.0.1:43117/mcp`, `GET /state`, `GET /health`), а команда `ferro mcp` запускает стандартный **MCP stdio-сервер** для Antigravity, Claude Code, Cursor, Codex CLI и любых других AI-агентов.
  - Нейросеть **видит всё то же самое, что видит человек в IDE** (открытые вкладки, текущий код в редакторе включая несохранённые правки, выбранную плату/COM-порт, подключённые платы, живой вывод Serial Monitor, показания Serial Plotter, ошибки компилятора/LSP) и может **редактировать код прямо в открытой вкладке, собирать, прошивать платы, слать команды в Serial и ставить библиотеки** в реальном времени!
  - Если GUI не запущен — `ferro mcp` автоматически работает в автономном headless-режиме прямо с железом через `ferro-core`.
  - Встроенный **Терминал / AI CLI** в нижней панели автоматически получает `FERRO_MCP_URL` — можно запускать любые CLI (`claude`, `codex`, `gemini`, `ferro`, `cargo`, `arduino-cli`) прямо внутри IDE.
- **✨ Современный оригинальный интерфейс (не копия Arduino IDE):**
  - Чистый Workbench с вертикальной **Activity Rail** слева (сворачиваемая боковая панель), центральной **Command Bar (`Ctrl+Shift+P`)**, нижней строкой статуса и **векторными кнопками-иконками без текстового шума** (с всплывающими подсказками).
  - **Настройки (`Ctrl+,`) в стиле `dpxrs-ws`:** плавающая карточка с затемнением или полноэкранный режим, левое двухуровневое дерево разделов с **мгновенным поиском и бейджами числа совпадений**, отдельные страницы и чистые карточки `SettingCard` / `SettingRow` с `ToggleSwitch`.
- **🍓 Raspberry Pi Linux SBC (SSH/SCP) и SWD `probe-rs` RTT:**
  - Деплой, сборка и запуск Rust/C++ приложений прямо на Raspberry Pi 3/4/5/Zero по SSH/SCP с выводом консоли в IDE + SWD-отладка и RTT-логи через `probe-rs`.

---

## Поддерживаемые устройства (22+ встроенных + расширяемо плагинами)

| Категория | Платы | Чипы | Поддержка C++ / Rust |
|---|---|---|---|
| **Arduino AVR (8-bit)** | Uno R3 (оригинал и клоны CH340/CP2102/FT232), Nano, Mega 2560, Leonardo / Pro Micro, Micro, Nano Every | ATmega328P, ATmega2560, ATmega32U4, ATmega4809 | `arduino-cli` / `avr-hal` + `avrdude` |
| **Arduino 32-bit** | Uno R4 Minima / WiFi, Nano 33 IoT / BLE / RP2040 Connect, Due | Renesas RA4M1, SAMD21, nRF52840, RP2040, SAM3X8E | `arduino-cli` / `cortex-m` / `embassy` |
| **Raspberry Pi MCU** | Pico / Pico H, Pico W / WH, Pico 2 / Pico 2 W, Debug Probe | RP2040, RP2350 | `arduino-pico` / `rp-pico`, `rp235x-hal`, встроенный **ELF→UF2** и `probe-rs` |
| **Raspberry Pi Linux SBC** | Raspberry Pi Zero / Zero 2 W, Raspberry Pi 3 / 4 / 5 | ARMv6 / ARM64 Linux | SSH/SCP деплой, `g++` / `cargo` + `rppal` |
| **Совместимые (бонус)** | ESP32 / ESP32-C3 / ESP32-S3, STM32 Nucleo / Blue Pill | Xtensa, RISC-V, STM32F1/F4 | `espflash`, `probe-rs`, `arduino-cli` |

---

## План реализации — статус

- [x] **Этап 1:** Ядро (`ferro-core`), каталог плат, USB/COM/UF2 детектор, автопоиск тулчейнов, Serial-движок и CLI (`ferro-cli`).
- [x] **Этап 2:** Быстрый нативный GUI (`ferro-ide` на Rust + `egui`), редактор кода Rust/C++, живой Serial Monitor и шаблоны проектов.
- [x] **Этап 3:** Полноценная компиляция и прошивка (C++ `arduino-cli`, Rust AVR `avrdude`, встроенный ELF→UF2 для Pico/Pico 2, `probe-rs`, `espflash`), авто-переподключение Serial и кликабельные ошибки компилятора.
- [x] **Этап 4:** Единый менеджер библиотек (C++ `arduino-cli` + Rust `crates.io`/`Cargo.toml`) и 1-клик установщик тулчейнов/таргетов/ядер.
- [x] **Этап 5:** LSP-клиент (`rust-analyzer` & `clangd`), живой **Serial Plotter** и интерактивный **Pinout Viewer**.
- [x] **Этап 6:** Деплой на Raspberry Pi Linux SBC по SSH/SCP, SWD `probe-rs` RTT, сохранение настроек (`settings.json`), автоопределение языка (RU/EN), движок тем и VS Code-style система плагинов.

---

## Быстрый старт

```powershell
# Сборка и запуск графической IDE (в release-режиме работает максимально быстро!)
cargo run --release -p ferro-ide

# CLI-утилиты:
cargo run -p ferro-cli -- scan          # Поиск подключённых Arduino / Raspberry Pi
cargo run -p ferro-cli -- doctor        # Диагностика тулчейнов и языка системы
cargo run -p ferro-cli -- boards        # Каталог всех плат (встроенные + плагины)
cargo run -p ferro-cli -- plugins       # Список установленных плагинов и тем
cargo run -p ferro-cli -- uf2 app.elf E:\app.uf2 --board rpi-pico
cargo run -p ferro-cli -- mcp           # Запуск MCP stdio-сервера для нейросетей (live-мост к IDE или headless)
cargo run -p ferro-cli -- mcp-config    # Вывести готовый JSON-конфиг mcpServers
```
