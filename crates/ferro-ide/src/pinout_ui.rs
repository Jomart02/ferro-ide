use crate::theme_ui::UiPalette;
use egui::{Color32, FontId, Pos2, Rect, RichText, Stroke, Ui, Vec2};
use ferro_core::UiLanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinoutBoard {
    ArduinoUno,
    ArduinoNano,
    RaspberryPiPico,
    RaspberryPiHeader40,
}

#[derive(Debug, Clone, Copy)]
enum PinKind {
    Power,
    Ground,
    Gpio,
    Analog,
    Comm,
    Control,
}

impl PinKind {
    fn color(self) -> Color32 {
        match self {
            Self::Power => Color32::from_rgb(230, 82, 82),
            Self::Ground => Color32::from_rgb(95, 102, 114),
            Self::Gpio => Color32::from_rgb(78, 198, 122),
            Self::Analog => Color32::from_rgb(235, 185, 76),
            Self::Comm => Color32::from_rgb(88, 168, 245),
            Self::Control => Color32::from_rgb(196, 128, 232),
        }
    }
}

struct PinInfo {
    label: &'static str,
    detail: &'static str,
    kind: PinKind,
}

pub fn show_pinout_viewer(
    ui: &mut Ui,
    selected: &mut PinoutBoard,
    lang: UiLanguage,
    palette: &UiPalette,
) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(selected, PinoutBoard::ArduinoUno, "Arduino Uno R3");
        ui.selectable_value(selected, PinoutBoard::ArduinoNano, "Arduino Nano");
        ui.selectable_value(
            selected,
            PinoutBoard::RaspberryPiPico,
            "Raspberry Pi Pico / Pico 2",
        );
        ui.selectable_value(
            selected,
            PinoutBoard::RaspberryPiHeader40,
            "Raspberry Pi 3/4/5/Zero (40-pin)",
        );

        ui.separator();
        for (lbl, kind) in [
            ("PWR", PinKind::Power),
            ("GND", PinKind::Ground),
            ("GPIO", PinKind::Gpio),
            ("ADC", PinKind::Analog),
            ("UART/I2C/SPI", PinKind::Comm),
            ("RST/RUN", PinKind::Control),
        ] {
            ui.label(RichText::new(format!("● {}", lbl)).small().color(kind.color()));
        }
    });

    ui.add_space(6.0);

    let (title, left_pins, right_pins) = match selected {
        PinoutBoard::ArduinoUno => (
            "ARDUINO UNO R3 (ATmega328P — 5V)",
            UNO_LEFT,
            UNO_RIGHT,
        ),
        PinoutBoard::ArduinoNano => (
            "ARDUINO NANO (ATmega328P — 5V)",
            NANO_LEFT,
            NANO_RIGHT,
        ),
        PinoutBoard::RaspberryPiPico => (
            "RASPBERRY PI PICO / PICO 2 (RP2040 / RP2350 — 3.3V)",
            PICO_LEFT,
            PICO_RIGHT,
        ),
        PinoutBoard::RaspberryPiHeader40 => (
            "RASPBERRY PI 40-PIN GPIO HEADER (3.3V Logic)",
            RPI40_LEFT,
            RPI40_RIGHT,
        ),
    };

    let rows = left_pins.len().max(right_pins.len());
    let row_h = 20.0_f32;
    let total_h = rows as f32 * row_h + 44.0;
    let total_w = ui.available_width().max(640.0);

    egui::ScrollArea::both()
        .id_salt("pinout_scroll")
        .show(ui, |ui| {
            let (rect, _resp) =
                ui.allocate_exact_size(Vec2::new(total_w, total_h), egui::Sense::hover());
            let painter = ui.painter_at(rect);

            painter.rect_filled(rect, 6.0, palette.bg_editor);

            let board_w = 190.0_f32;
            let cx = rect.center().x;
            let board_rect = Rect::from_min_max(
                Pos2::new(cx - board_w / 2.0, rect.top() + 26.0),
                Pos2::new(cx + board_w / 2.0, rect.top() + 34.0 + rows as f32 * row_h),
            );

            let pcb_color = match selected {
                PinoutBoard::ArduinoUno | PinoutBoard::ArduinoNano => {
                    Color32::from_rgb(16, 98, 118)
                }
                PinoutBoard::RaspberryPiPico | PinoutBoard::RaspberryPiHeader40 => {
                    Color32::from_rgb(22, 108, 62)
                }
            };

            painter.text(
                Pos2::new(cx, rect.top() + 12.0),
                egui::Align2::CENTER_CENTER,
                title,
                FontId::proportional(13.0),
                palette.accent,
            );

            painter.rect_filled(board_rect, 8.0, pcb_color);
            painter.rect_stroke(
                board_rect,
                8.0,
                Stroke::new(1.5_f32, Color32::from_rgb(210, 220, 230)),
                egui::StrokeKind::Inside,
            );

            let hover_pos = ui.input(|i| i.pointer.hover_pos());
            let mut hovered_tip: Option<String> = None;

            for i in 0..rows {
                let y = board_rect.top() + 14.0 + i as f32 * row_h;

                if let Some(pin) = left_pins.get(i) {
                    let dot = Pos2::new(board_rect.left() + 12.0, y);
                    painter.circle_filled(dot, 4.5, pin.kind.color());
                    let badge_rect = Rect::from_min_max(
                        Pos2::new(board_rect.left() - 210.0, y - 8.5),
                        Pos2::new(board_rect.left() - 6.0, y + 8.5),
                    );
                    painter.rect_filled(badge_rect, 3.0, pin.kind.color().gamma_multiply(0.22));
                    painter.text(
                        Pos2::new(badge_rect.right() - 6.0, y),
                        egui::Align2::RIGHT_CENTER,
                        pin.label,
                        FontId::monospace(11.5),
                        palette.text_primary,
                    );
                    if hover_pos.is_some_and(|p| badge_rect.contains(p) || p.distance(dot) < 8.0) {
                        hovered_tip = Some(format!("{} — {}", pin.label, pin.detail));
                    }
                }

                if let Some(pin) = right_pins.get(i) {
                    let dot = Pos2::new(board_rect.right() - 12.0, y);
                    painter.circle_filled(dot, 4.5, pin.kind.color());
                    let badge_rect = Rect::from_min_max(
                        Pos2::new(board_rect.right() + 6.0, y - 8.5),
                        Pos2::new(board_rect.right() + 210.0, y + 8.5),
                    );
                    painter.rect_filled(badge_rect, 3.0, pin.kind.color().gamma_multiply(0.22));
                    painter.text(
                        Pos2::new(badge_rect.left() + 6.0, y),
                        egui::Align2::LEFT_CENTER,
                        pin.label,
                        FontId::monospace(11.5),
                        palette.text_primary,
                    );
                    if hover_pos.is_some_and(|p| badge_rect.contains(p) || p.distance(dot) < 8.0) {
                        hovered_tip = Some(format!("{} — {}", pin.label, pin.detail));
                    }
                }
            }

            if let Some(tip) = hovered_tip {
                egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), egui::Id::new("pin_tip"), |ui| {
                    ui.label(RichText::new(tip).strong());
                });
            } else {
                painter.text(
                    board_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    lang.tr("Наведите на пин\nдля деталей", "Hover any pin\nfor details"),
                    FontId::proportional(11.5),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 175),
                );
            }
        });
}

static UNO_LEFT: &[PinInfo] = &[
    PinInfo { label: "IOREF", detail: "5V Reference", kind: PinKind::Power },
    PinInfo { label: "RESET", detail: "Active-LOW Reset", kind: PinKind::Control },
    PinInfo { label: "3.3V", detail: "3.3V Supply (50mA max)", kind: PinKind::Power },
    PinInfo { label: "5V", detail: "5V Regulated Supply", kind: PinKind::Power },
    PinInfo { label: "GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "VIN", detail: "External Power Input (7-12V)", kind: PinKind::Power },
    PinInfo { label: "A0 (PC0)", detail: "10-bit ADC Channel 0 / D14", kind: PinKind::Analog },
    PinInfo { label: "A1 (PC1)", detail: "10-bit ADC Channel 1 / D15", kind: PinKind::Analog },
    PinInfo { label: "A2 (PC2)", detail: "10-bit ADC Channel 2 / D16", kind: PinKind::Analog },
    PinInfo { label: "A3 (PC3)", detail: "10-bit ADC Channel 3 / D17", kind: PinKind::Analog },
    PinInfo { label: "A4 / SDA", detail: "ADC4 / I2C Data (SDA)", kind: PinKind::Comm },
    PinInfo { label: "A5 / SCL", detail: "ADC5 / I2C Clock (SCL)", kind: PinKind::Comm },
];

static UNO_RIGHT: &[PinInfo] = &[
    PinInfo { label: "D13 / SCK / LED", detail: "SPI Clock + Built-in LED", kind: PinKind::Comm },
    PinInfo { label: "D12 / MISO", detail: "SPI MISO (PB4)", kind: PinKind::Comm },
    PinInfo { label: "D11~ / MOSI", detail: "PWM + SPI MOSI (PB3)", kind: PinKind::Comm },
    PinInfo { label: "D10~ / SS", detail: "PWM + SPI SS (PB2)", kind: PinKind::Comm },
    PinInfo { label: "D9~ (PB1)", detail: "PWM Output (Timer1)", kind: PinKind::Gpio },
    PinInfo { label: "D8 (PB0)", detail: "Digital I/O", kind: PinKind::Gpio },
    PinInfo { label: "D7 (PD7)", detail: "Digital I/O", kind: PinKind::Gpio },
    PinInfo { label: "D6~ (PD6)", detail: "PWM Output (Timer0)", kind: PinKind::Gpio },
    PinInfo { label: "D5~ (PD5)", detail: "PWM Output (Timer0)", kind: PinKind::Gpio },
    PinInfo { label: "D4 (PD4)", detail: "Digital I/O", kind: PinKind::Gpio },
    PinInfo { label: "D3~ / INT1", detail: "PWM + External Interrupt 1", kind: PinKind::Gpio },
    PinInfo { label: "D2 / INT0", detail: "External Interrupt 0", kind: PinKind::Gpio },
    PinInfo { label: "D1 / TX", detail: "Hardware UART TX", kind: PinKind::Comm },
    PinInfo { label: "D0 / RX", detail: "Hardware UART RX", kind: PinKind::Comm },
];

static NANO_LEFT: &[PinInfo] = &[
    PinInfo { label: "D13 / SCK / LED", detail: "SPI SCK + Built-in LED", kind: PinKind::Comm },
    PinInfo { label: "3V3", detail: "3.3V Out", kind: PinKind::Power },
    PinInfo { label: "AREF", detail: "Analog Reference", kind: PinKind::Analog },
    PinInfo { label: "A0", detail: "ADC0 / D14", kind: PinKind::Analog },
    PinInfo { label: "A1", detail: "ADC1 / D15", kind: PinKind::Analog },
    PinInfo { label: "A2", detail: "ADC2 / D16", kind: PinKind::Analog },
    PinInfo { label: "A3", detail: "ADC3 / D17", kind: PinKind::Analog },
    PinInfo { label: "A4 / SDA", detail: "I2C SDA", kind: PinKind::Comm },
    PinInfo { label: "A5 / SCL", detail: "I2C SCL", kind: PinKind::Comm },
    PinInfo { label: "A6 (ADC only)", detail: "Analog Input only", kind: PinKind::Analog },
    PinInfo { label: "A7 (ADC only)", detail: "Analog Input only", kind: PinKind::Analog },
    PinInfo { label: "5V", detail: "5V Power", kind: PinKind::Power },
    PinInfo { label: "RST", detail: "Reset", kind: PinKind::Control },
    PinInfo { label: "GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "VIN", detail: "External 7-12V Input", kind: PinKind::Power },
];

static NANO_RIGHT: &[PinInfo] = &[
    PinInfo { label: "D12 / MISO", detail: "SPI MISO", kind: PinKind::Comm },
    PinInfo { label: "D11~ / MOSI", detail: "PWM + SPI MOSI", kind: PinKind::Comm },
    PinInfo { label: "D10~ / SS", detail: "PWM + SPI SS", kind: PinKind::Comm },
    PinInfo { label: "D9~", detail: "PWM", kind: PinKind::Gpio },
    PinInfo { label: "D8", detail: "GPIO", kind: PinKind::Gpio },
    PinInfo { label: "D7", detail: "GPIO", kind: PinKind::Gpio },
    PinInfo { label: "D6~", detail: "PWM", kind: PinKind::Gpio },
    PinInfo { label: "D5~", detail: "PWM", kind: PinKind::Gpio },
    PinInfo { label: "D4", detail: "GPIO", kind: PinKind::Gpio },
    PinInfo { label: "D3~ / INT1", detail: "PWM / INT1", kind: PinKind::Gpio },
    PinInfo { label: "D2 / INT0", detail: "INT0", kind: PinKind::Gpio },
    PinInfo { label: "GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "RST", detail: "Reset", kind: PinKind::Control },
    PinInfo { label: "D0 / RX", detail: "UART RX", kind: PinKind::Comm },
    PinInfo { label: "D1 / TX", detail: "UART TX", kind: PinKind::Comm },
];

static PICO_LEFT: &[PinInfo] = &[
    PinInfo { label: "1  GP0 (UART0 TX)", detail: "SPI0 RX / I2C0 SDA / UART0 TX", kind: PinKind::Comm },
    PinInfo { label: "2  GP1 (UART0 RX)", detail: "SPI0 CSn / I2C0 SCL / UART0 RX", kind: PinKind::Comm },
    PinInfo { label: "3  GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "4  GP2 (I2C1 SDA)", detail: "SPI0 SCK / I2C1 SDA / PWM1A", kind: PinKind::Gpio },
    PinInfo { label: "5  GP3 (I2C1 SCL)", detail: "SPI0 TX / I2C1 SCL / PWM1B", kind: PinKind::Gpio },
    PinInfo { label: "6  GP4 (I2C0 SDA)", detail: "SPI0 RX / I2C0 SDA / UART1 TX", kind: PinKind::Comm },
    PinInfo { label: "7  GP5 (I2C0 SCL)", detail: "SPI0 CSn / I2C0 SCL / UART1 RX", kind: PinKind::Comm },
    PinInfo { label: "8  GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "9  GP6", detail: "SPI0 SCK / I2C1 SDA / PWM3A", kind: PinKind::Gpio },
    PinInfo { label: "10 GP7", detail: "SPI0 TX / I2C1 SCL / PWM3B", kind: PinKind::Gpio },
    PinInfo { label: "11 GP8", detail: "SPI1 RX / I2C0 SDA / UART1 TX", kind: PinKind::Gpio },
    PinInfo { label: "12 GP9", detail: "SPI1 CSn / I2C0 SCL / UART1 RX", kind: PinKind::Gpio },
    PinInfo { label: "13 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "14 GP10", detail: "SPI1 SCK / I2C1 SDA / PWM5A", kind: PinKind::Gpio },
    PinInfo { label: "15 GP11", detail: "SPI1 TX / I2C1 SCL / PWM5B", kind: PinKind::Gpio },
    PinInfo { label: "16 GP12", detail: "SPI1 RX / I2C0 SDA / UART0 TX", kind: PinKind::Gpio },
    PinInfo { label: "17 GP13", detail: "SPI1 CSn / I2C0 SCL / UART0 RX", kind: PinKind::Gpio },
    PinInfo { label: "18 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "19 GP14", detail: "SPI1 SCK / I2C1 SDA / PWM7A", kind: PinKind::Gpio },
    PinInfo { label: "20 GP15", detail: "SPI1 TX / I2C1 SCL / PWM7B", kind: PinKind::Gpio },
];

static PICO_RIGHT: &[PinInfo] = &[
    PinInfo { label: "40 VBUS (5V USB)", detail: "5V from USB connector", kind: PinKind::Power },
    PinInfo { label: "39 VSYS (1.8-5.5V)", detail: "Main System Input Power", kind: PinKind::Power },
    PinInfo { label: "38 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "37 3V3_EN", detail: "Buck-Boost Enable", kind: PinKind::Control },
    PinInfo { label: "36 3V3 (OUT)", detail: "3.3V Regulated Output (300mA)", kind: PinKind::Power },
    PinInfo { label: "35 ADC_VREF", detail: "ADC Reference Voltage", kind: PinKind::Analog },
    PinInfo { label: "34 GP28 / ADC2", detail: "12-bit ADC Channel 2", kind: PinKind::Analog },
    PinInfo { label: "33 AGND", detail: "Analog Ground", kind: PinKind::Ground },
    PinInfo { label: "32 GP27 / ADC1", detail: "12-bit ADC Channel 1 / I2C1 SCL", kind: PinKind::Analog },
    PinInfo { label: "31 GP26 / ADC0", detail: "12-bit ADC Channel 0 / I2C1 SDA", kind: PinKind::Analog },
    PinInfo { label: "30 RUN", detail: "Reset (Pull LOW to reset)", kind: PinKind::Control },
    PinInfo { label: "29 GP22", detail: "GPIO / PWM3A", kind: PinKind::Gpio },
    PinInfo { label: "28 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "27 GP21", detail: "I2C0 SCL / PWM2B", kind: PinKind::Gpio },
    PinInfo { label: "26 GP20", detail: "I2C0 SDA / PWM2A", kind: PinKind::Gpio },
    PinInfo { label: "25 GP19 (SPI0 TX)", detail: "SPI0 TX / I2C1 SCL", kind: PinKind::Comm },
    PinInfo { label: "24 GP18 (SPI0 SCK)", detail: "SPI0 SCK / I2C1 SDA", kind: PinKind::Comm },
    PinInfo { label: "23 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "22 GP17 (SPI0 CSn)", detail: "SPI0 CSn / UART0 RX", kind: PinKind::Comm },
    PinInfo { label: "21 GP16 (SPI0 RX)", detail: "SPI0 RX / UART0 TX", kind: PinKind::Comm },
];

static RPI40_LEFT: &[PinInfo] = &[
    PinInfo { label: "1  3V3 Power", detail: "3.3V Supply", kind: PinKind::Power },
    PinInfo { label: "3  GPIO2 (SDA1)", detail: "I2C1 Data (1.8k pull-up)", kind: PinKind::Comm },
    PinInfo { label: "5  GPIO3 (SCL1)", detail: "I2C1 Clock (1.8k pull-up)", kind: PinKind::Comm },
    PinInfo { label: "7  GPIO4 (GPCLK0)", detail: "General Purpose Clock / 1-Wire", kind: PinKind::Gpio },
    PinInfo { label: "9  GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "11 GPIO17", detail: "GPIO17 / SPI1 CE1", kind: PinKind::Gpio },
    PinInfo { label: "13 GPIO27", detail: "GPIO27", kind: PinKind::Gpio },
    PinInfo { label: "15 GPIO22", detail: "GPIO22", kind: PinKind::Gpio },
    PinInfo { label: "17 3V3 Power", detail: "3.3V Supply", kind: PinKind::Power },
    PinInfo { label: "19 GPIO10 (MOSI)", detail: "SPI0 MOSI", kind: PinKind::Comm },
    PinInfo { label: "21 GPIO9 (MISO)", detail: "SPI0 MISO", kind: PinKind::Comm },
    PinInfo { label: "23 GPIO11 (SCLK)", detail: "SPI0 SCLK", kind: PinKind::Comm },
    PinInfo { label: "25 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "27 GPIO0 (ID_SD)", detail: "HAT EEPROM I2C Data", kind: PinKind::Control },
    PinInfo { label: "29 GPIO5", detail: "GPIO5", kind: PinKind::Gpio },
    PinInfo { label: "31 GPIO6", detail: "GPIO6", kind: PinKind::Gpio },
    PinInfo { label: "33 GPIO13 (PWM1)", detail: "Hardware PWM1", kind: PinKind::Gpio },
    PinInfo { label: "35 GPIO19 (PCM_FS)", detail: "PCM_FS / SPI1 MISO", kind: PinKind::Gpio },
    PinInfo { label: "37 GPIO26", detail: "GPIO26", kind: PinKind::Gpio },
    PinInfo { label: "39 GND", detail: "Ground", kind: PinKind::Ground },
];

static RPI40_RIGHT: &[PinInfo] = &[
    PinInfo { label: "2  5V Power", detail: "5V Supply", kind: PinKind::Power },
    PinInfo { label: "4  5V Power", detail: "5V Supply", kind: PinKind::Power },
    PinInfo { label: "6  GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "8  GPIO14 (TXD)", detail: "Hardware UART TX", kind: PinKind::Comm },
    PinInfo { label: "10 GPIO15 (RXD)", detail: "Hardware UART RX", kind: PinKind::Comm },
    PinInfo { label: "12 GPIO18 (PWM0)", detail: "Hardware PWM0 / PCM_CLK", kind: PinKind::Gpio },
    PinInfo { label: "14 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "16 GPIO23", detail: "GPIO23", kind: PinKind::Gpio },
    PinInfo { label: "18 GPIO24", detail: "GPIO24", kind: PinKind::Gpio },
    PinInfo { label: "20 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "22 GPIO25", detail: "GPIO25", kind: PinKind::Gpio },
    PinInfo { label: "24 GPIO8 (CE0)", detail: "SPI0 Chip Enable 0", kind: PinKind::Comm },
    PinInfo { label: "26 GPIO7 (CE1)", detail: "SPI0 Chip Enable 1", kind: PinKind::Comm },
    PinInfo { label: "28 GPIO1 (ID_SC)", detail: "HAT EEPROM I2C Clock", kind: PinKind::Control },
    PinInfo { label: "30 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "32 GPIO12 (PWM0)", detail: "Hardware PWM0", kind: PinKind::Gpio },
    PinInfo { label: "34 GND", detail: "Ground", kind: PinKind::Ground },
    PinInfo { label: "36 GPIO16", detail: "GPIO16 / SPI1 CE2", kind: PinKind::Gpio },
    PinInfo { label: "38 GPIO20", detail: "PCM_DIN / SPI1 MOSI", kind: PinKind::Gpio },
    PinInfo { label: "40 GPIO21", detail: "PCM_DOUT / SPI1 SCLK", kind: PinKind::Gpio },
];
