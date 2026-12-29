# FerroIDE Plugins & Themes Guide 🧩🎨

**FerroIDE** поддерживает расширяемую архитектуру в стиле **VS Code** — без тяжёлого Electron и без перезапуска IDE. Пользователь может устанавливать собственные темы оформления (`.json`) и плагины (`ferro-plugin.json`), расширяя IDE новыми платами, шаблонами, командами, сниппетами, темами и хуками сборки.

---

## Где хранятся плагины и темы

- **Пользовательские (глобальные):**
  - Windows: `%APPDATA%\FerroIDE\plugins\` и `%APPDATA%\FerroIDE\themes\`
  - Linux / macOS: `~/.config/ferro-ide/plugins/` и `~/.config/ferro-ide/themes/`
- **Локальные для проекта:**
  - `<project>/.ferro/plugins/` и `<project>/.ferro/themes/`

Все изменения можно применить мгновенно кнопкой **«Перезагрузить»** (`Reload`) во вкладке **🧩 Плагины** — без перезапуска IDE!

---

## Точки расширения (Contribution Points)

Каждый плагин описывается файлом `ferro-plugin.json` внутри папки `%APPDATA%\FerroIDE\plugins\<plugin-id>\ferro-plugin.json` (или создаётся в 1 клик кнопкой **«✨ Создать свой»** внутри IDE):

| Точка расширения | Что добавляет в FerroIDE |
|---|---|
| `contributes.themes` | Пользовательские цветовые темы интерфейса и подсветки синтаксиса Rust/C++. |
| `contributes.boards` | Новые микроконтроллеры (USB VID/PID, MCU, Arduino FQBN, Rust target, метод прошивки, baud rate). |
| `contributes.templates` | Готовые шаблоны проектов на Rust и C++. |
| `contributes.commands` | Пользовательские команды в **Палитре команд (`Ctrl+Shift+P`)** с подстановкой переменных `${projectDir}`, `${file}`, `${port}`, `${board}`, `${fqbn}`. |
| `contributes.snippets` | Быстрые фрагменты кода в меню **⚡ Сниппеты** и Палитре команд. |
| `contributes.hooks` | Скрипты жизненного цикла: `pre_build`, `post_build`, `pre_flash`, `post_flash`. |

---

## Пример `ferro-plugin.json`

```json
{
  "id": "user.my-stm32-pack",
  "name": "My STM32 & Formatter Pack",
  "version": "1.0.0",
  "author": "Artem",
  "description": "Добавляет плату Black Pill, сниппет и команду форматирования.",
  "contributes": {
    "boards": [
      {
        "id": "stm32-blackpill-f411",
        "name": "STM32F411 Black Pill",
        "family": "Stm32",
        "mcu": "STM32F411CEU6",
        "arch": "ArmCortexM4",
        "arduino_fqbn": "STMicroelectronics:stm32:GenF4:pnum=BLACKPILL_F411CE",
        "rust_target": "thumbv7em-none-eabihf",
        "rust_hal": "embassy-stm32",
        "flash_method": "ProbeRs",
        "default_baud": 115200,
        "usb_ids": [{ "vid": "0x0483", "pid": "0x5740" }]
      }
    ],
    "commands": [
      {
        "id": "format.clang",
        "title": "C++: Format current file (clang-format)",
        "program": "clang-format",
        "args": ["-i", "${file}"],
        "description": "Форматирует открытый C++ файл"
      }
    ],
    "snippets": [
      {
        "id": "uart-debug",
        "title": "Serial Debug Print",
        "language": "Cpp",
        "body": "Serial.printf(\"[DBG] millis=%lu\\n\", millis());\n",
        "description": "Выводит таймстемп в Serial"
      }
    ],
    "hooks": {
      "pre_build": null,
      "post_build": null,
      "pre_flash": null,
      "post_flash": null
    }
  }
}
```

---

## Пример пользовательской темы (`my-theme.json`)

Положите файл в `%APPDATA%\FerroIDE\themes\my-theme.json` или нажмите **«➕ Импорт темы (.json)»**:

```json
{
  "id": "custom-amber",
  "name": "Amber CRT",
  "author": "User",
  "is_light": false,
  "colors": {
    "bg_panel": "#141008",
    "bg_window": "#1A140B",
    "bg_editor": "#0F0B05",
    "bg_toolbar": "#1A140B",
    "bg_card": "#241B0E",
    "border": "#4D391C",
    "accent": "#FFB000",
    "selection": "#5C4012",
    "text_primary": "#FFE4A3",
    "text_muted": "#A68A56",
    "syntax_plain": "#FFE4A3",
    "syntax_keyword": "#FFB000",
    "syntax_type": "#FF7A33",
    "syntax_string": "#C7E87A",
    "syntax_comment": "#806A42",
    "syntax_number": "#FFD166",
    "syntax_macro": "#FF5E5B",
    "syntax_api": "#7CE8FF"
  }
}
```
