# FerroIDE ⚡🦀

**Быстрая нативная IDE для разработки под Arduino, Raspberry Pi и другие микроконтроллеры на Rust и C++.**

В отличие от стандартной Arduino IDE 2 (построенной на Electron/Chromium и потребляющей сотни мегабайт ОЗУ), **FerroIDE** написана целиком на **Rust** с GPU-ускоренным интерфейсом (`egui`/`eframe`). Она запускается мгновенно, автоматически находит подключённые платы и COM-порты (включая UF2-диски Raspberry Pi Pico), позволяет писать и компилировать код на **Rust** и **C++**, управлять библиотеками и смотреть вывод Serial-консоли в реальном времени.

---

## Варианты названия проекта

В качестве рабочего имени выбрано **FerroIDE**, но при желании проект легко переименовать в один из вариантов:

| Вариант | Идея / Смысл |
|---|---|
| **FerroIDE** *(выбрано)* | От *Ferrum* (железо / embedded) + Rust (окись железа). Короткое, техничное, подходит и для Rust, и для C++. |
| **OxideMCU** | Игра слов: Rust = Oxide + MCU (Microcontroller Unit). |
| **SparkForge** | «Кузница прошивок» — ассоциация с электроникой и высокой скоростью сборки. |
| **VoltStudio** | Нейтральное инженерное название без привязки к одному языку. |
| **Rustino** | Прямое слияние Rust + Arduino (дружелюбное, но меньше подчёркивает Raspberry Pi и C++). |

---

## Ключевые возможности

- **Мгновенный старт и малый вес** — нативный бинарник на Rust без Electron и браузерного движка.
- **Автоопределение устройств «из коробки»**:
  - Сканирование всех COM-портов с определением платы по **USB VID/PID**, описанию устройства и серийному номеру.
  - Распознавание оригинальных плат и популярных USB-UART мостов на клонах (`CH340`, `CP2102`, `FT232`, `PL2303`, `CH9102`).
  - Автоматическое обнаружение дисков загрузчика **UF2** (`RPI-RP2`, `RP2350` с чтением `INFO_UF2.TXT`) для Raspberry Pi Pico / Pico 2 в режиме BOOTSEL.
- **Два языка первого класса**:
  - **C++ / Arduino (`.ino`, `.cpp`, `.h`)** — через автообнаруженный `arduino-cli` (автоматически находит уже установленный `arduino-cli.exe` внутри вашей Arduino IDE!).
  - **Rust (`.rs`, `Cargo.toml`)** — через `cargo`, `rustup`, `avr-hal` / `rp-hal` / `embassy` / `esp-hal`, `avrdude`, `probe-rs`, `elf2uf2-rs` / `picotool`.
- **Встроенный редактор кода** — нумерация строк, подсветка синтаксиса для Rust и C++, вкладки файлов, быстрые шаблоны проектов.
- **Живой Serial Monitor** — многопоточное чтение COM-порта без фризов интерфейса, выбор скорости (300–921600 бод), отправка команд с выбором окончания строки (`\n`, `\r\n`, без), таймстемпы, автоскролл.
- **CLI-утилита `ferro-cli`** — быстрая проверка устройств (`scan`), тулчейнов (`doctor`), каталога плат (`boards`) и консольный монитор (`monitor`) из терминала.

---

## Поддерживаемые устройства

### 1. Arduino — семейство AVR (8-bit)
| Плата | Микроконтроллер | Определение (VID:PID / мост) | C++ (`arduino-cli`) | Rust (`avr-hal` / `avrdude`) |
|---|---|---|---|---|
| Arduino Uno R3 (оригинал и клоны) | ATmega328P | `2341:0043`, `2341:0001`, CH340, CP2102, FT232 | `arduino:avr:uno` | `avr-none` + `avrdude` |
| Arduino Nano (New / Old Bootloader) | ATmega328P | FT232 (`0403:6001`), CH340 (`1A86:7523`) | `arduino:avr:nano` | `avr-none` + `avrdude` |
| Arduino Mega 2560 | ATmega2560 | `2341:0042`, `2341:0010`, CH340 | `arduino:avr:mega` | `avr-none` + `avrdude` |
| Arduino Leonardo / Pro Micro | ATmega32U4 | `2341:8036`, `2341:0036`, `1B4F:9206` | `arduino:avr:leonardo` | `avr-none` + `avrdude` |
| Arduino Micro | ATmega32U4 | `2341:8037`, `2341:0037` | `arduino:avr:micro` | `avr-none` + `avrdude` |

### 2. Arduino — современные 32-bit (ARM / Renesas / RP2040)
| Плата | Микроконтроллер | Определение (VID:PID) | C++ (`arduino-cli`) | Rust target |
|---|---|---|---|---|
| Arduino Uno R4 Minima | Renesas RA4M1 (Cortex-M4) | `2341:0069` | `arduino:renesas_uno:minima` | `thumbv7em-none-eabihf` |
| Arduino Uno R4 WiFi | RA4M1 + ESP32-S3 | `2341:1002` | `arduino:renesas_uno:unor4wifi` | `thumbv7em-none-eabihf` |
| Arduino Nano Every | ATmega4809 | `2341:0058` | `arduino:megaavr:nona4809` | `avr-none` |
| Arduino Nano 33 IoT | SAMD21G18 | `2341:8057` | `arduino:samd:nano_33_iot` | `thumbv6m-none-eabi` |
| Arduino Nano 33 BLE | nRF52840 | `2341:805A` | `arduino:mbed_nano:nano33ble` | `thumbv7em-none-eabihf` |
| Arduino Nano RP2040 Connect | RP2040 | `2341:005E` | `arduino:mbed_nano:nanorp2040connect` | `thumbv6m-none-eabi` |
| Arduino Due | SAM3X8E (Cortex-M3) | `2341:003D`, `2341:003E` | `arduino:sam:arduino_due_x` | `thumbv7m-none-eabi` |
| Arduino Zero / MKR | SAMD21 | `2341:804D`, `2341:804E` | `arduino:samd:arduino_zero_native` | `thumbv6m-none-eabi` |

### 3. Raspberry Pi — микроконтроллеры (RP2040 / RP2350)
| Плата | Чип | Определение (USB / BOOTSEL) | C++ (`arduino-pico` / Pico SDK) | Rust (`rp-hal` / `embassy-rp`) |
|---|---|---|---|---|
| Raspberry Pi Pico / Pico H | RP2040 (Dual Cortex-M0+) | `2E8A:000A` (CDC), `2E8A:0003` (BOOTSEL), диск `RPI-RP2` | `rp2040:rp2040:rpipico` | `thumbv6m-none-eabi` + UF2 / `probe-rs` |
| Raspberry Pi Pico W / WH | RP2040 + CYW43439 Wi-Fi | `2E8A:000A`, `2E8A:0003`, диск `RPI-RP2` | `rp2040:rp2040:rpipicow` | `thumbv6m-none-eabi` + UF2 / `probe-rs` |
| Raspberry Pi Pico 2 / Pico 2 W | RP2350 (Cortex-M33 / RISC-V) | `2E8A:000F`, `2E8A:0009`, диск `RP2350` | `rp2040:rp2040:rpipico2` | `thumbv8m.main-none-eabihf` + UF2 / `probe-rs` |
| Raspberry Pi Debug Probe | RP2040 (CMSIS-DAP + UART) | `2E8A:000C` | Программатор/отладчик | `probe-rs` (SWD + RTT) |

### 4. Raspberry Pi — одноплатные компьютеры (Linux SBC)
| Плата | Архитектура | Подключение | Сборка и запуск |
|---|---|---|---|
| Raspberry Pi Zero / Zero 2 W | ARMv6 / ARM64 | USB Serial Gadget (`0525:A4A7`, `1D6B:0104`), UART, SSH *(Этап 6)* | `aarch64-unknown-linux-gnu` / `g++` |
| Raspberry Pi 3 / 4 / 5 | ARM64 (Cortex-A53/A72/A76) | USB-TTL UART консоль + деплой по SSH/SFTP *(Этап 6)* | `aarch64-unknown-linux-gnu` / `g++` |

### 5. Популярные совместимые платы (бонус)
| Плата | Чип | Определение | C++ | Rust |
|---|---|---|---|---|
| ESP32 / ESP32-S3 / ESP32-C3 / C6 | Xtensa / RISC-V | `303A:1001`, CP210x, CH340, CH9102 | `esp32:esp32:*` | `esp-hal` + `espflash` |
| ESP8266 (NodeMCU / Wemos D1 Mini) | Xtensa LX106 | CH340, CP2102 | `esp8266:esp8266:*` | `espflash` |
| STM32 Blue Pill / Nucleo | STM32F1/F4/H7 | ST-Link (`0483:3748`, `0483:374B`), CDC (`0483:5740`) | `STMicroelectronics:stm32:*` | `embassy-stm32` + `probe-rs` |

---

## План реализации (Roadmap)

### ✅ Этап 1 — Ядро, каталог плат, детектор устройств и CLI (`ferro-core` + `ferro-cli`)
- [x] Инициализация Cargo workspace и Git-репозитория в `C:\Programming\ferro-ide`.
- [x] Полный каталог плат (`board.rs`) с архитектурами, FQBN, Rust-таргетами и методами прошивки.
- [x] Модуль автообнаружения устройств (`device.rs`): COM-порты, USB VID/PID, эвристика клонов, UF2-диски (`RPI-RP2` / `RP2350`).
- [x] Автопоиск локальных тулчейнов (`toolchain.rs`): `rustc`, `cargo`, `rustup`, `arduino-cli` (включая встроенный в `Arduino IDE`), `avrdude`, `probe-rs`, `elf2uf2-rs`, `picotool`, `ravedude`, `espflash`.
- [x] Движок Serial-порта (`serial.rs`) и CLI-утилита `ferro-cli` (`scan`, `boards`, `doctor`, `monitor`) + unit-тесты.

### ✅ Этап 2 — Быстрый нативный GUI (`ferro-ide`), редактор Rust/C++ и Serial Monitor
- [x] Нативный интерфейс на `eframe`/`egui` с тёмной темой и поддержкой кириллицы (системные шрифты).
- [x] Панель устройств с фоновым автообновлением COM-портов и UF2-дисков в реальном времени.
- [x] Редактор кода с нумерацией строк, подсветкой синтаксиса для **Rust** и **C++ (Arduino)**, вкладками файлов и открытием/сохранением проектов.
- [x] Готовые шаблоны новых проектов: Arduino C++ (Blink + Serial), Rust AVR (Uno/Nano), Rust Raspberry Pi Pico (RP2040).
- [x] Интегрированный **Serial Monitor** (подключение/отключение, baud rate, отправка сообщений, окончания строк, таймстемпы, очистка) + панель логов сборки и статуса тулчейнов (`Toolchain Doctor`).

### 🔜 Этап 3 — Полноценная компиляция и прошивка (C++ & Rust)
- [ ] Интеграция `arduino-cli compile` и `arduino-cli upload` с автоматическим освобождением и возвратом COM-порта из Serial Monitor.
- [ ] Компиляция и прошивка Rust AVR (`cargo +nightly` / `avr-hal` → `.elf` → `avrdude`).
- [ ] Компиляция и прошивка Rust RP2040 / RP2350 (`cargo build` → конвертация в `.uf2` и автокопирование на `RPI-RP2`/`RP2350` или прошивка через `probe-rs` / `picotool`).
- [ ] Поддержка прошивки ESP32 (`espflash`) и STM32 (`probe-rs`).
- [ ] Парсинг ошибок компилятора (переход по клику к строке с ошибкой в редакторе).

### 🔜 Этап 4 — Единый менеджер библиотек и тулчейнов (C++ & Rust)
- [ ] Вкладка **Library Manager**:
  - Для **C++**: поиск, установка и удаление библиотек и ядер плат через `arduino-cli lib` и `arduino-cli core`.
  - Для **Rust**: поиск крейтов через `crates.io` API и управление `Cargo.toml` (`cargo add` / `cargo remove`).
- [ ] Мастер быстрой установки недостающих компонентов в один клик (`rustup target add`, `arduino-cli core install`, `probe-rs`, `elf2uf2-rs`, `ravedude`).

### 🔜 Этап 5 — Умная IDE: LSP, Serial Plotter и Pinout
- [ ] Автодополнение, подсказки типов и live-диагностика через `rust-analyzer` (Rust) и `clangd` (C++, уже есть в системе).
- [ ] **Serial Plotter** — построение графиков числовых данных с датчиков в реальном времени.
- [ ] Встроенный просмотрщик распиновки (**Pinout Viewer**) для Arduino Uno/Nano/Mega и Raspberry Pi Pico/Pico 2.

### 🔜 Этап 6 — Raspberry Pi Linux SBC (SSH), отладка и релиз
- [ ] Подключение к Raspberry Pi 3/4/5/Zero по SSH/SFTP: кросс-компиляция Rust/C++ на ПК, загрузка бинарника и запуск с выводом в консоль IDE.
- [ ] Отладка через `probe-rs` (RTT-логи без UART, брейкпоинты).
- [ ] Сохранение настроек, пользовательские темы и сборка релизного инсталлятора.

---

## Архитектура репозитория

```text
ferro-ide/
├── Cargo.toml                 # Cargo workspace
├── README.md                  # Документация, список устройств и Roadmap
└── crates/
    ├── ferro-core/            # Ядро: каталог плат, USB/COM/UF2 детектор, тулчейны, Serial, шаблоны
    ├── ferro-cli/             # Быстрый CLI (scan, boards, doctor, monitor)
    └── ferro-ide/             # Нативный GPU-ускоренный GUI на egui/eframe
```

---

## Быстрый старт

```powershell
# Проверка подключённых Arduino / Raspberry Pi устройств и COM-портов
cargo run -p ferro-cli -- scan

# Диагностика установленных тулчейнов (rustc, cargo, arduino-cli, avrdude и т.д.)
cargo run -p ferro-cli -- doctor

# Список всех поддерживаемых плат
cargo run -p ferro-cli -- boards

# Запуск графической IDE (в release-режиме работает максимально быстро)
cargo run --release -p ferro-ide
```
