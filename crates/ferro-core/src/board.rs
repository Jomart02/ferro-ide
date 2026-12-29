use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoardFamily {
    ArduinoAvr,
    ArduinoArm,
    RaspberryPiMcu,
    RaspberryPiSbc,
    Espressif,
    Stm32,
}

impl fmt::Display for BoardFamily {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArduinoAvr => write!(f, "Arduino AVR"),
            Self::ArduinoArm => write!(f, "Arduino 32-bit"),
            Self::RaspberryPiMcu => write!(f, "Raspberry Pi Pico (MCU)"),
            Self::RaspberryPiSbc => write!(f, "Raspberry Pi (Linux SBC)"),
            Self::Espressif => write!(f, "ESP32 / ESP8266"),
            Self::Stm32 => write!(f, "STM32"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Architecture {
    Avr,
    ArmCortexM0Plus,
    ArmCortexM3,
    ArmCortexM4,
    ArmCortexM33,
    Xtensa,
    RiscV32,
    Arm64Linux,
}

impl fmt::Display for Architecture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Avr => write!(f, "AVR 8-bit"),
            Self::ArmCortexM0Plus => write!(f, "ARM Cortex-M0+"),
            Self::ArmCortexM3 => write!(f, "ARM Cortex-M3"),
            Self::ArmCortexM4 => write!(f, "ARM Cortex-M4"),
            Self::ArmCortexM33 => write!(f, "ARM Cortex-M33 / RISC-V"),
            Self::Xtensa => write!(f, "Xtensa"),
            Self::RiscV32 => write!(f, "RISC-V 32-bit"),
            Self::Arm64Linux => write!(f, "ARM64 Linux"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FlashMethod {
    Avrdude,
    ArduinoCli,
    Uf2OrProbeRs,
    ProbeRs,
    Espflash,
    SshDeploy,
}

impl fmt::Display for FlashMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Avrdude => write!(f, "avrdude / arduino-cli"),
            Self::ArduinoCli => write!(f, "arduino-cli / bossac"),
            Self::Uf2OrProbeRs => write!(f, "UF2 Drive / picotool / probe-rs"),
            Self::ProbeRs => write!(f, "probe-rs (SWD)"),
            Self::Espflash => write!(f, "espflash / esptool"),
            Self::SshDeploy => write!(f, "SSH / SFTP"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsbId {
    pub vid: u16,
    pub pid: u16,
}

#[derive(Debug, Clone)]
pub struct BoardSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub family: BoardFamily,
    pub mcu: &'static str,
    pub arch: Architecture,
    pub arduino_fqbn: Option<&'static str>,
    pub rust_target: Option<&'static str>,
    pub rust_hal: &'static str,
    pub flash_method: FlashMethod,
    pub default_baud: u32,
    pub usb_ids: &'static [UsbId],
    pub uf2_board_hint: Option<&'static str>,
}

/// Complete catalog of built-in supported boards.
pub fn board_catalog() -> &'static [BoardSpec] {
    BOARDS
}

pub fn find_board_by_id(id: &str) -> Option<&'static BoardSpec> {
    BOARDS.iter().find(|b| b.id == id)
}

pub fn find_boards_by_usb(vid: u16, pid: u16) -> Vec<&'static BoardSpec> {
    BOARDS
        .iter()
        .filter(|b| b.usb_ids.iter().any(|u| u.vid == vid && u.pid == pid))
        .collect()
}

pub fn find_board_by_uf2_hint(info_text: &str) -> Option<&'static BoardSpec> {
    let lower = info_text.to_ascii_lowercase();
    BOARDS.iter().find(|b| {
        b.uf2_board_hint
            .map(|hint| lower.contains(&hint.to_ascii_lowercase()))
            .unwrap_or(false)
    })
}

static BOARDS: &[BoardSpec] = &[
    // --- Arduino AVR ---
    BoardSpec {
        id: "arduino-uno-r3",
        name: "Arduino Uno R3",
        family: BoardFamily::ArduinoAvr,
        mcu: "ATmega328P",
        arch: Architecture::Avr,
        arduino_fqbn: Some("arduino:avr:uno"),
        rust_target: Some("avr-none"),
        rust_hal: "arduino-hal / avr-hal",
        flash_method: FlashMethod::Avrdude,
        default_baud: 9600,
        usb_ids: &[
            UsbId { vid: 0x2341, pid: 0x0043 },
            UsbId { vid: 0x2341, pid: 0x0001 },
            UsbId { vid: 0x2A03, pid: 0x0043 },
            UsbId { vid: 0x2341, pid: 0x0243 },
        ],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-nano",
        name: "Arduino Nano (ATmega328P)",
        family: BoardFamily::ArduinoAvr,
        mcu: "ATmega328P",
        arch: Architecture::Avr,
        arduino_fqbn: Some("arduino:avr:nano"),
        rust_target: Some("avr-none"),
        rust_hal: "arduino-hal / avr-hal",
        flash_method: FlashMethod::Avrdude,
        default_baud: 9600,
        usb_ids: &[],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-mega-2560",
        name: "Arduino Mega 2560",
        family: BoardFamily::ArduinoAvr,
        mcu: "ATmega2560",
        arch: Architecture::Avr,
        arduino_fqbn: Some("arduino:avr:mega"),
        rust_target: Some("avr-none"),
        rust_hal: "arduino-hal / avr-hal",
        flash_method: FlashMethod::Avrdude,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2341, pid: 0x0042 },
            UsbId { vid: 0x2341, pid: 0x0010 },
            UsbId { vid: 0x2A03, pid: 0x0042 },
        ],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-leonardo",
        name: "Arduino Leonardo / Pro Micro",
        family: BoardFamily::ArduinoAvr,
        mcu: "ATmega32U4",
        arch: Architecture::Avr,
        arduino_fqbn: Some("arduino:avr:leonardo"),
        rust_target: Some("avr-none"),
        rust_hal: "arduino-hal / avr-hal",
        flash_method: FlashMethod::Avrdude,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2341, pid: 0x8036 },
            UsbId { vid: 0x2341, pid: 0x0036 },
            UsbId { vid: 0x1B4F, pid: 0x9206 },
            UsbId { vid: 0x1B4F, pid: 0x9205 },
        ],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-micro",
        name: "Arduino Micro",
        family: BoardFamily::ArduinoAvr,
        mcu: "ATmega32U4",
        arch: Architecture::Avr,
        arduino_fqbn: Some("arduino:avr:micro"),
        rust_target: Some("avr-none"),
        rust_hal: "arduino-hal / avr-hal",
        flash_method: FlashMethod::Avrdude,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2341, pid: 0x8037 },
            UsbId { vid: 0x2341, pid: 0x0037 },
        ],
        uf2_board_hint: None,
    },
    // --- Arduino Modern 32-bit ---
    BoardSpec {
        id: "arduino-uno-r4-minima",
        name: "Arduino Uno R4 Minima",
        family: BoardFamily::ArduinoArm,
        mcu: "Renesas RA4M1",
        arch: Architecture::ArmCortexM4,
        arduino_fqbn: Some("arduino:renesas_uno:minima"),
        rust_target: Some("thumbv7em-none-eabihf"),
        rust_hal: "ra4m1-pac / cortex-m",
        flash_method: FlashMethod::ArduinoCli,
        default_baud: 115200,
        usb_ids: &[UsbId { vid: 0x2341, pid: 0x0069 }],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-uno-r4-wifi",
        name: "Arduino Uno R4 WiFi",
        family: BoardFamily::ArduinoArm,
        mcu: "Renesas RA4M1 + ESP32-S3",
        arch: Architecture::ArmCortexM4,
        arduino_fqbn: Some("arduino:renesas_uno:unor4wifi"),
        rust_target: Some("thumbv7em-none-eabihf"),
        rust_hal: "ra4m1-pac / cortex-m",
        flash_method: FlashMethod::ArduinoCli,
        default_baud: 115200,
        usb_ids: &[UsbId { vid: 0x2341, pid: 0x1002 }],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-nano-every",
        name: "Arduino Nano Every",
        family: BoardFamily::ArduinoAvr,
        mcu: "ATmega4809",
        arch: Architecture::Avr,
        arduino_fqbn: Some("arduino:megaavr:nona4809"),
        rust_target: Some("avr-none"),
        rust_hal: "avr-hal",
        flash_method: FlashMethod::ArduinoCli,
        default_baud: 115200,
        usb_ids: &[UsbId { vid: 0x2341, pid: 0x0058 }],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-nano-33-iot",
        name: "Arduino Nano 33 IoT",
        family: BoardFamily::ArduinoArm,
        mcu: "SAMD21G18",
        arch: Architecture::ArmCortexM0Plus,
        arduino_fqbn: Some("arduino:samd:nano_33_iot"),
        rust_target: Some("thumbv6m-none-eabi"),
        rust_hal: "atsamd-hal",
        flash_method: FlashMethod::ArduinoCli,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2341, pid: 0x8057 },
            UsbId { vid: 0x2341, pid: 0x0057 },
        ],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-nano-33-ble",
        name: "Arduino Nano 33 BLE",
        family: BoardFamily::ArduinoArm,
        mcu: "nRF52840",
        arch: Architecture::ArmCortexM4,
        arduino_fqbn: Some("arduino:mbed_nano:nano33ble"),
        rust_target: Some("thumbv7em-none-eabihf"),
        rust_hal: "embassy-nrf / nrf52840-hal",
        flash_method: FlashMethod::ArduinoCli,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2341, pid: 0x805A },
            UsbId { vid: 0x2341, pid: 0x005A },
        ],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "arduino-nano-rp2040",
        name: "Arduino Nano RP2040 Connect",
        family: BoardFamily::ArduinoArm,
        mcu: "RP2040",
        arch: Architecture::ArmCortexM0Plus,
        arduino_fqbn: Some("arduino:mbed_nano:nanorp2040connect"),
        rust_target: Some("thumbv6m-none-eabi"),
        rust_hal: "rp2040-hal / embassy-rp",
        flash_method: FlashMethod::Uf2OrProbeRs,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2341, pid: 0x005E },
            UsbId { vid: 0x2341, pid: 0x805E },
        ],
        uf2_board_hint: Some("nano rp2040"),
    },
    BoardSpec {
        id: "arduino-due",
        name: "Arduino Due",
        family: BoardFamily::ArduinoArm,
        mcu: "ATSAM3X8E",
        arch: Architecture::ArmCortexM3,
        arduino_fqbn: Some("arduino:sam:arduino_due_x"),
        rust_target: Some("thumbv7m-none-eabi"),
        rust_hal: "cortex-m",
        flash_method: FlashMethod::ArduinoCli,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2341, pid: 0x003D },
            UsbId { vid: 0x2341, pid: 0x003E },
        ],
        uf2_board_hint: None,
    },
    // --- Raspberry Pi Microcontrollers ---
    BoardSpec {
        id: "rpi-pico",
        name: "Raspberry Pi Pico / Pico H",
        family: BoardFamily::RaspberryPiMcu,
        mcu: "RP2040",
        arch: Architecture::ArmCortexM0Plus,
        arduino_fqbn: Some("rp2040:rp2040:rpipico"),
        rust_target: Some("thumbv6m-none-eabi"),
        rust_hal: "rp-pico / embassy-rp",
        flash_method: FlashMethod::Uf2OrProbeRs,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2E8A, pid: 0x000A },
            UsbId { vid: 0x2E8A, pid: 0x0003 },
            UsbId { vid: 0x2E8A, pid: 0x0005 },
        ],
        uf2_board_hint: Some("rpi-rp2"),
    },
    BoardSpec {
        id: "rpi-pico-w",
        name: "Raspberry Pi Pico W / WH",
        family: BoardFamily::RaspberryPiMcu,
        mcu: "RP2040 + CYW43439 Wi-Fi",
        arch: Architecture::ArmCortexM0Plus,
        arduino_fqbn: Some("rp2040:rp2040:rpipicow"),
        rust_target: Some("thumbv6m-none-eabi"),
        rust_hal: "embassy-rp + cyw43",
        flash_method: FlashMethod::Uf2OrProbeRs,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2E8A, pid: 0x000A },
            UsbId { vid: 0x2E8A, pid: 0x0003 },
        ],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "rpi-pico-2",
        name: "Raspberry Pi Pico 2 / Pico 2 W",
        family: BoardFamily::RaspberryPiMcu,
        mcu: "RP2350",
        arch: Architecture::ArmCortexM33,
        arduino_fqbn: Some("rp2040:rp2040:rpipico2"),
        rust_target: Some("thumbv8m.main-none-eabihf"),
        rust_hal: "rp235x-hal / embassy-rp",
        flash_method: FlashMethod::Uf2OrProbeRs,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x2E8A, pid: 0x000F },
            UsbId { vid: 0x2E8A, pid: 0x0009 },
        ],
        uf2_board_hint: Some("rp2350"),
    },
    BoardSpec {
        id: "rpi-debug-probe",
        name: "Raspberry Pi Debug Probe (CMSIS-DAP)",
        family: BoardFamily::RaspberryPiMcu,
        mcu: "RP2040 (SWD + UART)",
        arch: Architecture::ArmCortexM0Plus,
        arduino_fqbn: None,
        rust_target: None,
        rust_hal: "probe-rs",
        flash_method: FlashMethod::ProbeRs,
        default_baud: 115200,
        usb_ids: &[UsbId { vid: 0x2E8A, pid: 0x000C }],
        uf2_board_hint: None,
    },
    // --- Raspberry Pi Linux SBC ---
    BoardSpec {
        id: "rpi-zero",
        name: "Raspberry Pi Zero / Zero 2 W",
        family: BoardFamily::RaspberryPiSbc,
        mcu: "BCM2835 / BCM2710A1",
        arch: Architecture::Arm64Linux,
        arduino_fqbn: None,
        rust_target: Some("aarch64-unknown-linux-gnu"),
        rust_hal: "rppal (Linux GPIO/SPI/I2C)",
        flash_method: FlashMethod::SshDeploy,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x0525, pid: 0xA4A7 },
            UsbId { vid: 0x1D6B, pid: 0x0104 },
        ],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "rpi-sbc-4-5",
        name: "Raspberry Pi 3 / 4 / 5",
        family: BoardFamily::RaspberryPiSbc,
        mcu: "BCM2711 / BCM2712",
        arch: Architecture::Arm64Linux,
        arduino_fqbn: None,
        rust_target: Some("aarch64-unknown-linux-gnu"),
        rust_hal: "rppal (Linux GPIO/SPI/I2C)",
        flash_method: FlashMethod::SshDeploy,
        default_baud: 115200,
        usb_ids: &[],
        uf2_board_hint: None,
    },
    // --- ESP32 / ESP8266 ---
    BoardSpec {
        id: "esp32-devkit",
        name: "ESP32 DevKit / WROOM",
        family: BoardFamily::Espressif,
        mcu: "ESP32",
        arch: Architecture::Xtensa,
        arduino_fqbn: Some("esp32:esp32:esp32"),
        rust_target: Some("xtensa-esp32-none-elf"),
        rust_hal: "esp-hal",
        flash_method: FlashMethod::Espflash,
        default_baud: 115200,
        usb_ids: &[UsbId { vid: 0x303A, pid: 0x1001 }],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "esp32-c3",
        name: "ESP32-C3 (RISC-V)",
        family: BoardFamily::Espressif,
        mcu: "ESP32-C3",
        arch: Architecture::RiscV32,
        arduino_fqbn: Some("esp32:esp32:esp32c3"),
        rust_target: Some("riscv32imc-unknown-none-elf"),
        rust_hal: "esp-hal",
        flash_method: FlashMethod::Espflash,
        default_baud: 115200,
        usb_ids: &[UsbId { vid: 0x303A, pid: 0x1001 }],
        uf2_board_hint: None,
    },
    BoardSpec {
        id: "esp32-s3",
        name: "ESP32-S3",
        family: BoardFamily::Espressif,
        mcu: "ESP32-S3",
        arch: Architecture::Xtensa,
        arduino_fqbn: Some("esp32:esp32:esp32s3"),
        rust_target: Some("xtensa-esp32s3-none-elf"),
        rust_hal: "esp-hal",
        flash_method: FlashMethod::Espflash,
        default_baud: 115200,
        usb_ids: &[UsbId { vid: 0x303A, pid: 0x1001 }],
        uf2_board_hint: None,
    },
    // --- STM32 ---
    BoardSpec {
        id: "stm32-f4-nucleo",
        name: "STM32 Nucleo / Blue Pill",
        family: BoardFamily::Stm32,
        mcu: "STM32F1 / STM32F4",
        arch: Architecture::ArmCortexM4,
        arduino_fqbn: Some("STMicroelectronics:stm32:GenF4"),
        rust_target: Some("thumbv7em-none-eabihf"),
        rust_hal: "embassy-stm32 / stm32f4xx-hal",
        flash_method: FlashMethod::ProbeRs,
        default_baud: 115200,
        usb_ids: &[
            UsbId { vid: 0x0483, pid: 0x3748 },
            UsbId { vid: 0x0483, pid: 0x374B },
            UsbId { vid: 0x0483, pid: 0x5740 },
        ],
        uf2_board_hint: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_arduino_and_rpi() {
        let all = board_catalog();
        assert!(all.len() >= 15);
        assert!(find_board_by_id("arduino-uno-r3").is_some());
        assert!(find_board_by_id("rpi-pico").is_some());
        assert!(find_board_by_id("rpi-pico-2").is_some());
    }

    #[test]
    fn matches_uno_and_pico_usb_ids() {
        let uno = find_boards_by_usb(0x2341, 0x0043);
        assert_eq!(uno.len(), 1);
        assert_eq!(uno[0].id, "arduino-uno-r3");

        let pico = find_boards_by_usb(0x2E8A, 0x000A);
        assert!(!pico.is_empty());
        assert!(pico.iter().any(|b| b.id == "rpi-pico"));
    }
}
