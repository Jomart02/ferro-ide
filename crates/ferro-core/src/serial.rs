use chrono::Local;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use thiserror::Error;

const MAX_LOG_ENTRIES: usize = 4000;

#[derive(Debug, Error)]
pub enum SerialError {
    #[error("Не удалось открыть порт {port} ({baud} бод): {source}")]
    OpenFailed {
        port: String,
        baud: u32,
        #[source]
        source: serialport::Error,
    },
    #[error("Serial-порт не подключён")]
    NotConnected,
    #[error("Ошибка отправки данных: {0}")]
    SendFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    None,
    Lf,
    Cr,
    CrLf,
}

impl LineEnding {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "",
            Self::Lf => "\n",
            Self::Cr => "\r",
            Self::CrLf => "\r\n",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "Без окончания",
            Self::Lf => "LF (\\n)",
            Self::Cr => "CR (\\r)",
            Self::CrLf => "CRLF (\\r\\n)",
        }
    }

    pub fn all() -> &'static [LineEnding] {
        &[Self::Lf, Self::CrLf, Self::Cr, Self::None]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SerialDirection {
    Rx,
    Tx,
    System,
    Error,
}

#[derive(Debug, Clone)]
pub struct SerialEntry {
    pub timestamp: String,
    pub direction: SerialDirection,
    pub text: String,
}

enum SerialCommand {
    Send(Vec<u8>),
    PulseDtrReset,
}

pub struct SerialMonitor {
    logs: Arc<Mutex<VecDeque<SerialEntry>>>,
    running: Arc<AtomicBool>,
    connected_port: Arc<Mutex<Option<(String, u32)>>>,
    rx_bytes: Arc<AtomicU64>,
    tx_bytes: Arc<AtomicU64>,
    cmd_tx: Option<mpsc::Sender<SerialCommand>>,
    worker: Option<JoinHandle<()>>,
}

impl Default for SerialMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SerialMonitor {
    pub fn new() -> Self {
        Self {
            logs: Arc::new(Mutex::new(VecDeque::with_capacity(512))),
            running: Arc::new(AtomicBool::new(false)),
            connected_port: Arc::new(Mutex::new(None)),
            rx_bytes: Arc::new(AtomicU64::new(0)),
            tx_bytes: Arc::new(AtomicU64::new(0)),
            cmd_tx: None,
            worker: None,
        }
    }

    pub fn is_connected(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn active_connection(&self) -> Option<(String, u32)> {
        self.connected_port.lock().ok().and_then(|g| g.clone())
    }

    pub fn rx_bytes(&self) -> u64 {
        self.rx_bytes.load(Ordering::Relaxed)
    }

    pub fn tx_bytes(&self) -> u64 {
        self.tx_bytes.load(Ordering::Relaxed)
    }

    pub fn snapshot_logs(&self) -> Vec<SerialEntry> {
        self.logs
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.logs.lock() {
            g.clear();
        }
        self.rx_bytes.store(0, Ordering::Relaxed);
        self.tx_bytes.store(0, Ordering::Relaxed);
    }

    pub fn connect(&mut self, port_name: &str, baud_rate: u32) -> Result<(), SerialError> {
        self.disconnect();

        let mut port = serialport::new(port_name, baud_rate)
            .timeout(Duration::from_millis(50))
            .open()
            .map_err(|source| SerialError::OpenFailed {
                port: port_name.to_string(),
                baud: baud_rate,
                source,
            })?;

        let _ = port.write_data_terminal_ready(true);

        self.running.store(true, Ordering::SeqCst);
        if let Ok(mut cp) = self.connected_port.lock() {
            *cp = Some((port_name.to_string(), baud_rate));
        }

        push_log(
            &self.logs,
            SerialDirection::System,
            format!("Подключено к {} @ {} бод", port_name, baud_rate),
        );

        let (tx, rx) = mpsc::channel::<SerialCommand>();
        self.cmd_tx = Some(tx);

        let running = Arc::clone(&self.running);
        let logs = Arc::clone(&self.logs);
        let connected_port = Arc::clone(&self.connected_port);
        let rx_bytes = Arc::clone(&self.rx_bytes);
        let tx_bytes = Arc::clone(&self.tx_bytes);
        let port_label = port_name.to_string();

        let handle = thread::spawn(move || {
            let mut buf = [0u8; 1024];
            let mut line_acc = String::new();

            while running.load(Ordering::Relaxed) {
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        SerialCommand::Send(data) => match port.write_all(&data) {
                            Ok(()) => {
                                let _ = port.flush();
                                tx_bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
                            }
                            Err(err) => {
                                push_log(
                                    &logs,
                                    SerialDirection::Error,
                                    format!("Ошибка записи в {}: {}", port_label, err),
                                );
                            }
                        },
                        SerialCommand::PulseDtrReset => {
                            let _ = port.write_data_terminal_ready(false);
                            thread::sleep(Duration::from_millis(120));
                            let _ = port.write_data_terminal_ready(true);
                            push_log(
                                &logs,
                                SerialDirection::System,
                                "Отправлен импульс DTR Reset".to_string(),
                            );
                        }
                    }
                }

                match port.read(&mut buf) {
                    Ok(n) if n > 0 => {
                        rx_bytes.fetch_add(n as u64, Ordering::Relaxed);
                        let chunk = String::from_utf8_lossy(&buf[..n]);
                        for ch in chunk.chars() {
                            if ch == '\r' {
                                continue;
                            }
                            if ch == '\n' {
                                let line = std::mem::take(&mut line_acc);
                                push_log(&logs, SerialDirection::Rx, line);
                            } else {
                                line_acc.push(ch);
                                if line_acc.len() >= 512 {
                                    let line = std::mem::take(&mut line_acc);
                                    push_log(&logs, SerialDirection::Rx, line);
                                }
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {
                        if !line_acc.is_empty() {
                            let line = std::mem::take(&mut line_acc);
                            push_log(&logs, SerialDirection::Rx, line);
                        }
                    }
                    Err(e) => {
                        push_log(
                            &logs,
                            SerialDirection::Error,
                            format!("Соединение с {} прервано: {}", port_label, e),
                        );
                        break;
                    }
                }
            }

            if !line_acc.is_empty() {
                push_log(&logs, SerialDirection::Rx, line_acc);
            }
            running.store(false, Ordering::SeqCst);
            if let Ok(mut cp) = connected_port.lock() {
                *cp = None;
            }
            push_log(
                &logs,
                SerialDirection::System,
                format!("Отключено от {}", port_label),
            );
        });

        self.worker = Some(handle);
        Ok(())
    }

    pub fn disconnect(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self.cmd_tx = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        if let Ok(mut cp) = self.connected_port.lock() {
            *cp = None;
        }
    }

    pub fn send_text(&self, text: &str, ending: LineEnding) -> Result<(), SerialError> {
        let tx = self.cmd_tx.as_ref().ok_or(SerialError::NotConnected)?;
        let mut payload = text.to_string();
        payload.push_str(ending.as_str());
        push_log(&self.logs, SerialDirection::Tx, text.to_string());
        tx.send(SerialCommand::Send(payload.into_bytes()))
            .map_err(|e| SerialError::SendFailed(e.to_string()))
    }

    pub fn pulse_dtr_reset(&self) -> Result<(), SerialError> {
        let tx = self.cmd_tx.as_ref().ok_or(SerialError::NotConnected)?;
        tx.send(SerialCommand::PulseDtrReset)
            .map_err(|e| SerialError::SendFailed(e.to_string()))
    }
}

impl Drop for SerialMonitor {
    fn drop(&mut self) {
        self.disconnect();
    }
}

fn push_log(logs: &Arc<Mutex<VecDeque<SerialEntry>>>, direction: SerialDirection, text: String) {
    let timestamp = Local::now().format("%H:%M:%S%.3f").to_string();
    if let Ok(mut guard) = logs.lock() {
        if guard.len() >= MAX_LOG_ENTRIES {
            guard.pop_front();
        }
        guard.push_back(SerialEntry {
            timestamp,
            direction,
            text,
        });
    }
}

pub const STANDARD_BAUD_RATES: &[u32] = &[
    300, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 74880, 115200, 230400, 250000, 460800,
    921600,
];
