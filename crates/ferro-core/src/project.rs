use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectLanguage {
    Rust,
    Cpp,
}

impl ProjectLanguage {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Cpp => "C++ (Arduino)",
        }
    }

    pub fn from_extension(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("rs") | Some("toml") => Self::Rust,
            _ => Self::Cpp,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProjectTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub language: ProjectLanguage,
    pub default_board_id: &'static str,
    pub main_file_name: &'static str,
    pub files: &'static [(&'static str, &'static str)],
}

pub fn builtin_templates() -> &'static [ProjectTemplate] {
    TEMPLATES
}

pub fn create_project_from_template(
    template: &ProjectTemplate,
    target_dir: &Path,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(target_dir)?;
    for (rel_path, content) in template.files {
        let full = target_dir.join(rel_path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&full, content)?;
    }
    Ok(target_dir.join(template.main_file_name))
}

#[derive(Debug, Clone)]
pub enum RunnerEvent {
    Started(String),
    Stdout(String),
    Stderr(String),
    Finished { success: bool, exit_code: Option<i32> },
    Error(String),
}

pub struct TaskRunner;

impl TaskRunner {
    pub fn spawn(
        program: PathBuf,
        args: Vec<String>,
        cwd: Option<PathBuf>,
    ) -> mpsc::Receiver<RunnerEvent> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let cmd_display = format!("{} {}", program.display(), args.join(" "));
            let _ = tx.send(RunnerEvent::Started(cmd_display));

            let mut cmd = Command::new(&program);
            cmd.args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            if let Some(dir) = &cwd {
                cmd.current_dir(dir);
            }
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(RunnerEvent::Error(format!(
                        "Не удалось запустить {}: {}",
                        program.display(),
                        e
                    )));
                    return;
                }
            };

            let stdout = child.stdout.take();
            let stderr = child.stderr.take();

            let tx_out = tx.clone();
            let h_out = thread::spawn(move || {
                if let Some(out) = stdout {
                    for line in BufReader::new(out).lines().map_while(Result::ok) {
                        let _ = tx_out.send(RunnerEvent::Stdout(line));
                    }
                }
            });

            let tx_err = tx.clone();
            let h_err = thread::spawn(move || {
                if let Some(err) = stderr {
                    for line in BufReader::new(err).lines().map_while(Result::ok) {
                        let _ = tx_err.send(RunnerEvent::Stderr(line));
                    }
                }
            });

            let status = child.wait();
            let _ = h_out.join();
            let _ = h_err.join();

            match status {
                Ok(st) => {
                    let _ = tx.send(RunnerEvent::Finished {
                        success: st.success(),
                        exit_code: st.code(),
                    });
                }
                Err(e) => {
                    let _ = tx.send(RunnerEvent::Error(format!(
                        "Ошибка ожидания процесса: {}",
                        e
                    )));
                }
            }
        });
        rx
    }
}

static TEMPLATES: &[ProjectTemplate] = &[
    ProjectTemplate {
        id: "cpp-arduino-blink",
        name: "Arduino C++ — Blink + Serial",
        language: ProjectLanguage::Cpp,
        default_board_id: "arduino-uno-r3",
        main_file_name: "sketch.ino",
        files: &[(
            "sketch.ino",
            r#"// FerroIDE — шаблон C++ для Arduino (Uno / Nano / Mega / R4 / Pico)
#include <Arduino.h>

const int LED_PIN = LED_BUILTIN;
unsigned long counter = 0;

void setup() {
  pinMode(LED_PIN, OUTPUT);
  Serial.begin(115200);
  while (!Serial && millis() < 2000) {
    delay(10);
  }
  Serial.println("FerroIDE C++ sketch started!");
}

void loop() {
  digitalWrite(LED_PIN, HIGH);
  Serial.print("[Tick ");
  Serial.print(++counter);
  Serial.println("] LED ON");
  delay(500);

  digitalWrite(LED_PIN, LOW);
  Serial.println("LED OFF");
  delay(500);
}
"#,
        )],
    },
    ProjectTemplate {
        id: "rust-arduino-avr",
        name: "Rust — Arduino Uno/Nano (avr-hal)",
        language: ProjectLanguage::Rust,
        default_board_id: "arduino-uno-r3",
        main_file_name: "src/main.rs",
        files: &[
            (
                "rust-toolchain.toml",
                r#"[toolchain]
channel = "nightly"
components = ["rust-src"]
"#,
            ),
            (
                ".cargo/config.toml",
                r#"[build]
target = "avr-none"

[target.avr-none]
linker = "avr-gcc"
rustflags = [
    "-C", "target-cpu=atmega328p",
]

[unstable]
build-std = ["core"]
"#,
            ),
            (
                "Cargo.toml",
                r#"[package]
name = "ferro-avr-blink"
version = "0.1.0"
edition = "2021"

[dependencies]
panic-halt = "1.0"
ufmt = "0.2"
nb = "1.1"
embedded-hal = "1.0"

[dependencies.arduino-hal]
git = "https://github.com/rahix/avr-hal"
features = ["arduino-uno"]

[profile.dev]
panic = "abort"
lto = true
opt-level = "s"

[profile.release]
panic = "abort"
codegen-units = 1
lto = true
opt-level = "s"
"#,
            ),
            (
                "src/main.rs",
                r#"#![no_std]
#![no_main]

use panic_halt as _;

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);

    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);
    let mut led = pins.d13.into_output();

    ufmt::uwriteln!(&mut serial, "FerroIDE Rust AVR started!\r").unwrap();

    let mut tick: u32 = 0;
    loop {
        tick = tick.wrapping_add(1);
        led.set_high();
        ufmt::uwriteln!(&mut serial, "[Tick {}] LED ON\r", tick).unwrap();
        arduino_hal::delay_ms(500);

        led.set_low();
        arduino_hal::delay_ms(500);
    }
}
"#,
            ),
        ],
    },
    ProjectTemplate {
        id: "rust-rpi-pico",
        name: "Rust — Raspberry Pi Pico (rp-pico)",
        language: ProjectLanguage::Rust,
        default_board_id: "rpi-pico",
        main_file_name: "src/main.rs",
        files: &[
            (
                "Cargo.toml",
                r#"[package]
name = "ferro-pico-blink"
version = "0.1.0"
edition = "2021"

[dependencies]
cortex-m = "0.7"
cortex-m-rt = "0.7"
embedded-hal = "1.0"
panic-halt = "1.0"
rp-pico = "0.9"

[profile.release]
codegen-units = 1
debug = 2
lto = true
opt-level = "s"
"#,
            ),
            (
                ".cargo/config.toml",
                r#"[build]
target = "thumbv6m-none-eabi"

[target.thumbv6m-none-eabi]
runner = "elf2uf2-rs -d"
rustflags = [
    "-C", "link-arg=--nmagic",
    "-C", "link-arg=-Tlink.x",
]
"#,
            ),
            (
                "src/main.rs",
                r#"#![no_std]
#![no_main]

use embedded_hal::digital::OutputPin;
use panic_halt as _;
use rp_pico::entry;
use rp_pico::hal::{
    clocks::{init_clocks_and_plls, Clock},
    pac,
    sio::Sio,
    watchdog::Watchdog,
};

#[entry]
fn main() -> ! {
    let mut pac = pac::Peripherals::take().unwrap();
    let core = pac::CorePeripherals::take().unwrap();
    let mut watchdog = Watchdog::new(pac.WATCHDOG);
    let sio = Sio::new(pac.SIO);

    let external_xtal_freq_hz = 12_000_000u32;
    let clocks = init_clocks_and_plls(
        external_xtal_freq_hz,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();

    let mut delay = cortex_m::delay::Delay::new(core.SYST, clocks.system_clock.freq().to_Hz());
    let pins = rp_pico::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    let mut led_pin = pins.led.into_push_pull_output();

    loop {
        let _ = led_pin.set_high();
        delay.delay_ms(500);
        let _ = led_pin.set_low();
        delay.delay_ms(500);
    }
}
"#,
            ),
        ],
    },
    ProjectTemplate {
        id: "rust-rpi-pico2",
        name: "Rust — Raspberry Pi Pico 2 (RP2350)",
        language: ProjectLanguage::Rust,
        default_board_id: "rpi-pico-2",
        main_file_name: "src/main.rs",
        files: &[
            (
                "Cargo.toml",
                r#"[package]
name = "ferro-pico2-blink"
version = "0.1.0"
edition = "2021"

[dependencies]
cortex-m = "0.7"
cortex-m-rt = "0.7"
embedded-hal = "1.0"
panic-halt = "1.0"
rp235x-hal = { version = "0.3", features = ["binary-info", "critical-section-impl", "rt"] }
"#,
            ),
            (
                ".cargo/config.toml",
                r#"[build]
target = "thumbv8m.main-none-eabihf"

[target.thumbv8m.main-none-eabihf]
runner = "picotool load -u -v -x -t elf"
"#,
            ),
            (
                "src/main.rs",
                r#"#![no_std]
#![no_main]

use embedded_hal::digital::OutputPin;
use panic_halt as _;
use rp235x_hal as hal;

#[hal::entry]
fn main() -> ! {
    let mut pac = hal::pac::Peripherals::take().unwrap();
    let mut watchdog = hal::Watchdog::new(pac.WATCHDOG);

    let clocks = hal::clocks::init_clocks_and_plls(
        12_000_000u32,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .unwrap();

    let mut timer = hal::Timer::new_timer0(pac.TIMER0, &mut pac.RESETS, &clocks);
    let sio = hal::Sio::new(pac.SIO);
    let pins = hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    let mut led = pins.gpio25.into_push_pull_output();

    loop {
        let _ = led.set_high();
        timer.delay_ms(500);
        let _ = led.set_low();
        timer.delay_ms(500);
    }
}
"#,
            ),
        ],
    },
    ProjectTemplate {
        id: "rust-rpi-linux-sbc",
        name: "Rust — Raspberry Pi 3/4/5/Zero (Linux GPIO)",
        language: ProjectLanguage::Rust,
        default_board_id: "rpi-sbc-4-5",
        main_file_name: "src/main.rs",
        files: &[
            (
                "Cargo.toml",
                r#"[package]
name = "ferro-rpi-linux"
version = "0.1.0"
edition = "2021"

[dependencies]
rppal = "0.19"
"#,
            ),
            (
                "src/main.rs",
                r#"use rppal::gpio::Gpio;
use std::error::Error;
use std::thread;
use std::time::Duration;

const GPIO_LED: u8 = 17; // Physical pin 11 on Raspberry Pi 40-pin header

fn main() -> Result<(), Box<dyn Error>> {
    println!("FerroIDE Raspberry Pi Linux Rust app started!");
    let mut pin = Gpio::new()?.get(GPIO_LED)?.into_output();
    for tick in 1..=20 {
        pin.set_high();
        println!("[Tick {tick}] GPIO{GPIO_LED} HIGH");
        thread::sleep(Duration::from_millis(500));
        pin.set_low();
        println!("[Tick {tick}] GPIO{GPIO_LED} LOW");
        thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}
"#,
            ),
        ],
    },
];
