use crate::board::{find_board_by_uf2_hint, find_boards_by_usb};
use serde::{Deserialize, Serialize};
use serialport::{SerialPortInfo, SerialPortType, UsbPortInfo};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceConnection {
    SerialPort(String),
    Uf2Drive(PathBuf),
}

impl DeviceConnection {
    pub fn display_label(&self) -> String {
        match self {
            Self::SerialPort(port) => port.clone(),
            Self::Uf2Drive(path) => format!("UF2 ({})", path.display()),
        }
    }

    pub fn com_port(&self) -> Option<&str> {
        match self {
            Self::SerialPort(port) => Some(port.as_str()),
            Self::Uf2Drive(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceConfidence {
    Exact,
    UsbBridgeClone,
    UnknownSerial,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedDevice {
    pub connection: DeviceConnection,
    pub display_name: String,
    pub matched_board_id: Option<String>,
    pub confidence: DeviceConfidence,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial_number: Option<String>,
    pub notes: Option<String>,
}

impl DetectedDevice {
    pub fn vid_pid_hex(&self) -> Option<String> {
        match (self.vid, self.pid) {
            (Some(v), Some(p)) => Some(format!("{:04X}:{:04X}", v, p)),
            _ => None,
        }
    }

    pub fn short_label(&self) -> String {
        format!("{} — {}", self.connection.display_label(), self.display_name)
    }
}

pub struct DeviceScanner;

impl DeviceScanner {
    /// Scan all connected serial ports and UF2 bootloader drives (e.g. Raspberry Pi Pico BOOTSEL).
    pub fn scan_all() -> Vec<DetectedDevice> {
        let mut devices = Vec::new();

        if let Ok(ports) = serialport::available_ports() {
            for port in ports {
                devices.push(classify_serial_port(&port));
            }
        }

        devices.extend(scan_uf2_drives());

        devices.sort_by(|a, b| {
            let rank = |d: &DetectedDevice| match d.confidence {
                DeviceConfidence::Exact => 0,
                DeviceConfidence::UsbBridgeClone => 1,
                DeviceConfidence::UnknownSerial => 2,
            };
            rank(a)
                .cmp(&rank(b))
                .then_with(|| a.connection.display_label().cmp(&b.connection.display_label()))
        });

        devices
    }
}

pub fn classify_usb_bridge(vid: u16, pid: u16) -> Option<(&'static str, &'static str, &'static str)> {
    match (vid, pid) {
        (0x1A86, 0x7523) | (0x1A86, 0x7522) => Some((
            "CH340 USB-Serial (клон Arduino Uno/Nano / ESP)",
            "arduino-uno-r3",
            "Мост WCH CH340 — выберите точную плату (Uno, Nano, Mega или ESP) в панели сверху.",
        )),
        (0x1A86, 0x55D4) => Some((
            "CH9102 USB-Serial (Arduino / ESP32)",
            "esp32-devkit",
            "Мост WCH CH9102 — часто используется в ESP32 и клонах Arduino.",
        )),
        (0x10C4, 0xEA60) => Some((
            "CP2102/CP210x USB-UART (ESP32 / Arduino / RPi UART)",
            "esp32-devkit",
            "Мост Silicon Labs CP210x — используется в ESP32, клонах Arduino и USB-TTL для Raspberry Pi.",
        )),
        (0x0403, 0x6001) | (0x0403, 0x6015) => Some((
            "FTDI FT232 USB-UART (Arduino Nano / USB-TTL)",
            "arduino-nano",
            "Чип FTDI FT232 — классический мост для Arduino Nano и UART-подключения к Raspberry Pi.",
        )),
        (0x067B, 0x2303) => Some((
            "Prolific PL2303 USB-UART (UART / Raspberry Pi)",
            "rpi-sbc-4-5",
            "USB-TTL адаптер PL2303 — часто применяется для UART-консоли Raspberry Pi.",
        )),
        _ => None,
    }
}

fn classify_serial_port(port: &SerialPortInfo) -> DetectedDevice {
    match &port.port_type {
        SerialPortType::UsbPort(usb) => classify_usb_port(&port.port_name, usb),
        SerialPortType::BluetoothPort => DetectedDevice {
            connection: DeviceConnection::SerialPort(port.port_name.clone()),
            display_name: "Bluetooth Serial Port".to_string(),
            matched_board_id: None,
            confidence: DeviceConfidence::UnknownSerial,
            vid: None,
            pid: None,
            manufacturer: None,
            product: None,
            serial_number: None,
            notes: Some("Bluetooth COM-порт (например HC-05/HC-06 или встроенный BT).".to_string()),
        },
        SerialPortType::PciPort => DetectedDevice {
            connection: DeviceConnection::SerialPort(port.port_name.clone()),
            display_name: "PCI / Встроенный COM-порт".to_string(),
            matched_board_id: None,
            confidence: DeviceConfidence::UnknownSerial,
            vid: None,
            pid: None,
            manufacturer: None,
            product: None,
            serial_number: None,
            notes: None,
        },
        SerialPortType::Unknown => DetectedDevice {
            connection: DeviceConnection::SerialPort(port.port_name.clone()),
            display_name: "Неизвестный Serial-порт".to_string(),
            matched_board_id: None,
            confidence: DeviceConfidence::UnknownSerial,
            vid: None,
            pid: None,
            manufacturer: None,
            product: None,
            serial_number: None,
            notes: None,
        },
    }
}

pub fn classify_usb_port(port_name: &str, usb: &UsbPortInfo) -> DetectedDevice {
    let matches = find_boards_by_usb(usb.vid, usb.pid);
    if !matches.is_empty() {
        let best = pick_best_usb_match(&matches, usb.product.as_deref());
        let name = if matches.len() > 1 {
            format!("{} (и совместимые)", best.name)
        } else {
            best.name.to_string()
        };
        return DetectedDevice {
            connection: DeviceConnection::SerialPort(port_name.to_string()),
            display_name: name,
            matched_board_id: Some(best.id.to_string()),
            confidence: DeviceConfidence::Exact,
            vid: Some(usb.vid),
            pid: Some(usb.pid),
            manufacturer: usb.manufacturer.clone(),
            product: usb.product.clone(),
            serial_number: usb.serial_number.clone(),
            notes: Some(format!("Точное совпадение USB VID:PID ({:04X}:{:04X})", usb.vid, usb.pid)),
        };
    }

    if let Some((bridge_name, default_board_id, note)) = classify_usb_bridge(usb.vid, usb.pid) {
        return DetectedDevice {
            connection: DeviceConnection::SerialPort(port_name.to_string()),
            display_name: bridge_name.to_string(),
            matched_board_id: Some(default_board_id.to_string()),
            confidence: DeviceConfidence::UsbBridgeClone,
            vid: Some(usb.vid),
            pid: Some(usb.pid),
            manufacturer: usb.manufacturer.clone(),
            product: usb.product.clone(),
            serial_number: usb.serial_number.clone(),
            notes: Some(note.to_string()),
        };
    }

    let fallback_name = usb
        .product
        .clone()
        .or_else(|| usb.manufacturer.clone())
        .unwrap_or_else(|| format!("USB Serial ({:04X}:{:04X})", usb.vid, usb.pid));

    DetectedDevice {
        connection: DeviceConnection::SerialPort(port_name.to_string()),
        display_name: fallback_name,
        matched_board_id: None,
        confidence: DeviceConfidence::UnknownSerial,
        vid: Some(usb.vid),
        pid: Some(usb.pid),
        manufacturer: usb.manufacturer.clone(),
        product: usb.product.clone(),
        serial_number: usb.serial_number.clone(),
        notes: None,
    }
}

fn pick_best_usb_match<'a>(
    matches: &[&'a crate::board::BoardSpec],
    product: Option<&str>,
) -> &'a crate::board::BoardSpec {
    if let Some(prod) = product {
        let lower = prod.to_ascii_lowercase();
        for board in matches {
            if lower.contains("pico w") && board.id == "rpi-pico-w" {
                return board;
            }
            if lower.contains("pico 2") && board.id == "rpi-pico-2" {
                return board;
            }
            if lower.contains("c3") && board.id == "esp32-c3" {
                return board;
            }
            if lower.contains("s3") && board.id == "esp32-s3" {
                return board;
            }
        }
    }
    matches[0]
}

/// Detect UF2 bootloader mass-storage drives (Raspberry Pi Pico `RPI-RP2`, Pico 2 `RP2350`, etc.).
pub fn scan_uf2_drives() -> Vec<DetectedDevice> {
    let mut found = Vec::new();
    for root in candidate_drive_roots() {
        let info_file = root.join("INFO_UF2.TXT");
        if info_file.is_file() {
            let content = std::fs::read_to_string(&info_file).unwrap_or_default();
            let model_line = content
                .lines()
                .find(|l| l.starts_with("Model:"))
                .map(|l| l.trim_start_matches("Model:").trim().to_string());
            let board_id_line = content
                .lines()
                .find(|l| l.starts_with("Board-ID:"))
                .map(|l| l.trim_start_matches("Board-ID:").trim().to_string());

            let matched = find_board_by_uf2_hint(&content);
            let display_name = match (matched, model_line.as_deref()) {
                (Some(b), _) => format!("{} [BOOTSEL UF2]", b.name),
                (None, Some(m)) => format!("{} [BOOTSEL UF2]", m),
                (None, None) => "UF2 Bootloader Drive".to_string(),
            };

            found.push(DetectedDevice {
                connection: DeviceConnection::Uf2Drive(root),
                display_name,
                matched_board_id: matched.map(|b| b.id.to_string()),
                confidence: DeviceConfidence::Exact,
                vid: None,
                pid: None,
                manufacturer: Some("Raspberry Pi / UF2".to_string()),
                product: model_line,
                serial_number: board_id_line,
                notes: Some("Плата в режиме загрузчика BOOTSEL — готова к копированию .uf2 прошивки!".to_string()),
            });
        }
    }
    found
}

fn candidate_drive_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(target_os = "windows")]
    {
        for letter in b'D'..=b'Z' {
            let drive = PathBuf::from(format!("{}:\\", letter as char));
            if drive.exists() {
                roots.push(drive);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(entries) = std::fs::read_dir("/Volumes") {
            for e in entries.flatten() {
                roots.push(e.path());
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        for base in ["/media", "/run/media", "/mnt"] {
            if let Ok(entries) = std::fs::read_dir(base) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        roots.push(p.clone());
                        if let Ok(sub) = std::fs::read_dir(&p) {
                            for s in sub.flatten() {
                                roots.push(s.path());
                            }
                        }
                    }
                }
            }
        }
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_arduino_uno_original() {
        let usb = UsbPortInfo {
            vid: 0x2341,
            pid: 0x0043,
            serial_number: Some("12345".into()),
            manufacturer: Some("Arduino".into()),
            product: Some("Arduino Uno".into()),
        };
        let dev = classify_usb_port("COM4", &usb);
        assert_eq!(dev.confidence, DeviceConfidence::Exact);
        assert_eq!(dev.matched_board_id.as_deref(), Some("arduino-uno-r3"));
    }

    #[test]
    fn classifies_ch340_clone() {
        let usb = UsbPortInfo {
            vid: 0x1A86,
            pid: 0x7523,
            serial_number: None,
            manufacturer: Some("wch.cn".into()),
            product: Some("USB-SERIAL CH340".into()),
        };
        let dev = classify_usb_port("COM7", &usb);
        assert_eq!(dev.confidence, DeviceConfidence::UsbBridgeClone);
        assert_eq!(dev.matched_board_id.as_deref(), Some("arduino-uno-r3"));
    }

    #[test]
    fn classifies_rpi_pico_usb() {
        let usb = UsbPortInfo {
            vid: 0x2E8A,
            pid: 0x000A,
            serial_number: Some("E6614103E7".into()),
            manufacturer: Some("Raspberry Pi".into()),
            product: Some("Pico".into()),
        };
        let dev = classify_usb_port("COM9", &usb);
        assert_eq!(dev.confidence, DeviceConfidence::Exact);
        assert_eq!(dev.matched_board_id.as_deref(), Some("rpi-pico"));
    }
}
