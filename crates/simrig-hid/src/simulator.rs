use simrig_core::{DeviceId, DeviceInfo, HidEnumerator, HidTransport, Result, SimrigError};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimFirmware {
    /// `bcdDevice = 0x0009`: Linear axis only (no mode/threshold/deadzones).
    V9,
    /// `bcdDevice = 0x000A`: Report mode + trigger threshold, no deadzones.
    V10,
    /// `bcdDevice = 0x000B`: Full feature set (mode + threshold + front/rear deadzones).
    V11,
}

impl SimFirmware {
    pub fn bcd_device(self) -> u16 {
        match self {
            Self::V9 => 0x0009,
            Self::V10 => 0x000A,
            Self::V11 => 0x000B,
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "v9" | "9" => Some(Self::V9),
            "v10" | "10" => Some(Self::V10),
            "v11" | "11" => Some(Self::V11),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct SimState {
    mode: u8,
    threshold: u8,
    front_deadzone: u8,
    rear_deadzone: u8,
    pending_replies: VecDeque<Vec<u8>>,
    started: Instant,
}

impl SimState {
    fn new() -> Self {
        Self {
            mode: 1,
            threshold: 50,
            front_deadzone: 2,
            rear_deadzone: 3,
            pending_replies: VecDeque::new(),
            started: Instant::now(),
        }
    }
}

/// Thread-safe simulated PXN HB-S transport implementing verified Report `0x01` & `0x02` behavior.
#[derive(Clone)]
pub struct SimulatedPxnHbsTransport {
    info: DeviceInfo,
    state: Arc<Mutex<SimState>>,
}

impl SimulatedPxnHbsTransport {
    pub fn new(firmware: SimFirmware) -> Self {
        let bcd = firmware.bcd_device();
        Self {
            info: DeviceInfo {
                id: DeviceId::new(0x11FF, 0xA701),
                name: format!("PXN HB-S (Simulated fw 0x{bcd:04X})"),
                manufacturer: "PXN (Simulated)".to_string(),
                serial: Some("SIM-HBS-0001".to_string()),
                path: format!("sim://pxn-hb-s/fw-{bcd:04x}"),
                bcd_device: bcd,
                simulated: true,
            },
            state: Arc::new(Mutex::new(SimState::new())),
        }
    }

    fn current_input_report(&self) -> Vec<u8> {
        let guard = self.state.lock().expect("sim state lock");
        let elapsed = guard.started.elapsed().as_secs_f32();
        // Smooth 0..1..0 triangle/sine pull wave over a 4-second period.
        let phase = (elapsed * 1.57).sin().abs();
        let mut norm = phase;

        // Simulate on-device deadzones when firmware >= 0x0B.
        if self.info.bcd_device >= 0x000B {
            let front = f32::from(guard.front_deadzone) / 100.0;
            let rear = f32::from(guard.rear_deadzone) / 100.0;
            let span = (1.0 - front - rear).max(0.01);
            norm = ((norm - front) / span).clamp(0.0, 1.0);
        }

        let raw = (norm * 65535.0).round() as u16;
        let pct = (norm * 100.0).round() as u8;
        let button_bit = if guard.mode == 2 && pct >= guard.threshold {
            0x01
        } else {
            0x00
        };

        let [lo, hi] = raw.to_le_bytes();
        let mut pkt = vec![0u8; 64];
        pkt[0] = 0x01;
        pkt[1] = button_bit;
        pkt[2] = lo;
        pkt[3] = hi;
        pkt
    }
}

impl HidTransport for SimulatedPxnHbsTransport {
    fn device_info(&self) -> &DeviceInfo {
        &self.info
    }

    fn read_timeout(&mut self, buf: &mut [u8], _timeout_ms: i32) -> Result<usize> {
        {
            let mut guard = self.state.lock().expect("sim state lock");
            if let Some(reply) = guard.pending_replies.pop_front() {
                let n = reply.len().min(buf.len());
                buf[..n].copy_from_slice(&reply[..n]);
                return Ok(n);
            }
        }
        let input = self.current_input_report();
        let n = input.len().min(buf.len());
        buf[..n].copy_from_slice(&input[..n]);
        Ok(n)
    }

    fn write(&mut self, data: &[u8]) -> Result<usize> {
        if data.len() < 2 || data[0] != 0x02 {
            return Err(SimrigError::Protocol(
                "simulated HB-S expects Report ID 0x02".into(),
            ));
        }

        let mut guard = self.state.lock().expect("sim state lock");
        match data[1] {
            // Set Report Mode & Threshold: [0x02, 0xA1, mode, threshold]
            0xA1 => {
                if self.info.bcd_device < 0x000A {
                    return Err(SimrigError::UnsupportedCapability {
                        device: self.info.name.clone(),
                        capability: "report_mode".into(),
                    });
                }
                if data.len() < 4 {
                    return Err(SimrigError::Protocol("0xA1 requires 4 bytes".into()));
                }
                guard.mode = data[2];
                guard.threshold = data[3];
            }
            // Query Report Mode & Threshold: [0x02, 0xA2]
            0xA2 => {
                if self.info.bcd_device >= 0x000A {
                    let (mode, threshold) = (guard.mode, guard.threshold);
                    guard
                        .pending_replies
                        .push_back(vec![0x02, 0xA2, mode, threshold]);
                }
            }
            // Set Deadzones: [0x02, 0xA3, front, rear]
            0xA3 => {
                if self.info.bcd_device < 0x000B {
                    return Err(SimrigError::UnsupportedCapability {
                        device: self.info.name.clone(),
                        capability: "deadzones".into(),
                    });
                }
                if data.len() < 4 {
                    return Err(SimrigError::Protocol("0xA3 requires 4 bytes".into()));
                }
                guard.front_deadzone = data[2];
                guard.rear_deadzone = data[3];
            }
            // Query Deadzones: [0x02, 0xA4]
            0xA4 => {
                if self.info.bcd_device >= 0x000B {
                    let (front, rear) = (guard.front_deadzone, guard.rear_deadzone);
                    guard
                        .pending_replies
                        .push_back(vec![0x02, 0xA4, front, rear]);
                }
            }
            other => {
                return Err(SimrigError::Protocol(format!(
                    "unknown simulated HB-S command 0x{other:02X}"
                )));
            }
        }
        Ok(data.len())
    }
}

/// Enumerator that serves a persistent [`SimulatedPxnHbsTransport`] instance.
pub struct SimulatedEnumerator {
    transport: SimulatedPxnHbsTransport,
}

impl SimulatedEnumerator {
    pub fn new(firmware: SimFirmware) -> Self {
        Self {
            transport: SimulatedPxnHbsTransport::new(firmware),
        }
    }
}

impl HidEnumerator for SimulatedEnumerator {
    fn enumerate(&self) -> Result<Vec<DeviceInfo>> {
        Ok(vec![self.transport.device_info().clone()])
    }

    fn open_path(&self, path: &str) -> Result<Box<dyn HidTransport>> {
        if path == self.transport.device_info().path {
            Ok(Box::new(self.transport.clone()))
        } else {
            Err(SimrigError::DeviceNotFound(path.to_string()))
        }
    }
}
