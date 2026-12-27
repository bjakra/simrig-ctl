use simrig_core::{
    Deadzones, DeviceCapabilities, DeviceId, DeviceInfo, HandbrakeDevice, HandbrakeInputState,
    HidTransport, ReportMode, ReportModeConfig, Result, SimrigError,
};

pub const PXN_VID: u16 = 0x11FF;
pub const PXN_HBS_PID: u16 = 0xA701;

pub const REPORT_ID_INPUT: u8 = 0x01;
pub const REPORT_ID_CONFIG: u8 = 0x02;

pub const CMD_SET_REPORT_MODE: u8 = 0xA1;
pub const CMD_GET_REPORT_MODE: u8 = 0xA2;
pub const CMD_SET_DEADZONES: u8 = 0xA3;
pub const CMD_GET_DEADZONES: u8 = 0xA4;

pub const MIN_FW_REPORT_MODE: u16 = 0x000A;
pub const MIN_FW_DEADZONES: u16 = 0x000B;

pub const MAX_THRESHOLD_PERCENT: u8 = 100;
pub const MAX_DEADZONE_PERCENT: u8 = 10;

pub struct PxnHbsDevice {
    transport: Box<dyn HidTransport>,
    info: DeviceInfo,
    caps: DeviceCapabilities,
}

impl PxnHbsDevice {
    pub const ID: DeviceId = DeviceId::new(PXN_VID, PXN_HBS_PID);

    pub fn new(transport: Box<dyn HidTransport>) -> Self {
        let mut info = transport.device_info().clone();
        if info.name.is_empty() || info.name == "Unknown HID Device" {
            info.name = "PXN HB-S Handbrake".to_string();
        }
        let caps = Self::capabilities_for_firmware(info.bcd_device);
        Self {
            transport,
            info,
            caps,
        }
    }

    pub fn capabilities_for_firmware(bcd_device: u16) -> DeviceCapabilities {
        let has_mode = bcd_device >= MIN_FW_REPORT_MODE;
        let has_deadzone = bcd_device >= MIN_FW_DEADZONES;
        DeviceCapabilities {
            live_input: true,
            report_mode: has_mode,
            trigger_threshold: has_mode,
            threshold_range: if has_mode {
                (0, MAX_THRESHOLD_PERCENT)
            } else {
                (0, 0)
            },
            deadzones: has_deadzone,
            deadzone_range: if has_deadzone {
                (0, MAX_DEADZONE_PERCENT)
            } else {
                (0, 0)
            },
            manual_calibration: false,
            response_curves: false,
        }
    }

    pub fn parse_input_report(packet: &[u8]) -> Result<Option<HandbrakeInputState>> {
        if packet.is_empty() {
            return Ok(None);
        }
        if packet[0] != REPORT_ID_INPUT {
            return Ok(None);
        }
        if packet.len() < 4 {
            return Err(SimrigError::Protocol(format!(
                "input report 0x01 too short: {} bytes (expected >= 4)",
                packet.len()
            )));
        }
        let button_pressed = (packet[1] & 0x01) != 0;
        let axis_raw = u16::from_le_bytes([packet[2], packet[3]]);
        Ok(Some(HandbrakeInputState::from_raw(
            axis_raw,
            button_pressed,
        )))
    }

    pub fn encode_set_report_mode(config: ReportModeConfig) -> Result<[u8; 4]> {
        if config.threshold > MAX_THRESHOLD_PERCENT {
            return Err(SimrigError::InvalidParameter {
                name: "threshold",
                value: config.threshold.to_string(),
                expected: "0..=100",
            });
        }
        Ok([
            REPORT_ID_CONFIG,
            CMD_SET_REPORT_MODE,
            config.mode as u8,
            config.threshold,
        ])
    }

    pub const fn encode_get_report_mode() -> [u8; 2] {
        [REPORT_ID_CONFIG, CMD_GET_REPORT_MODE]
    }

    pub fn parse_report_mode_response(packet: &[u8]) -> Result<ReportModeConfig> {
        if packet.len() < 4 || packet[0] != REPORT_ID_CONFIG || packet[1] != CMD_GET_REPORT_MODE {
            return Err(SimrigError::Protocol(
                "invalid Report Mode (0xA2) response".into(),
            ));
        }
        let mode = ReportMode::from_u8(packet[2]).ok_or_else(|| {
            SimrigError::Protocol(format!("unknown report mode byte: 0x{:02X}", packet[2]))
        })?;
        let threshold = packet[3].min(MAX_THRESHOLD_PERCENT);
        Ok(ReportModeConfig { mode, threshold })
    }

    pub fn encode_set_deadzones(deadzones: Deadzones) -> Result<[u8; 4]> {
        if deadzones.front > MAX_DEADZONE_PERCENT {
            return Err(SimrigError::InvalidParameter {
                name: "front_deadzone",
                value: deadzones.front.to_string(),
                expected: "0..=10",
            });
        }
        if deadzones.rear > MAX_DEADZONE_PERCENT {
            return Err(SimrigError::InvalidParameter {
                name: "rear_deadzone",
                value: deadzones.rear.to_string(),
                expected: "0..=10",
            });
        }
        Ok([
            REPORT_ID_CONFIG,
            CMD_SET_DEADZONES,
            deadzones.front,
            deadzones.rear,
        ])
    }

    pub const fn encode_get_deadzones() -> [u8; 2] {
        [REPORT_ID_CONFIG, CMD_GET_DEADZONES]
    }

    pub fn parse_deadzones_response(packet: &[u8]) -> Result<Deadzones> {
        if packet.len() < 4 || packet[0] != REPORT_ID_CONFIG || packet[1] != CMD_GET_DEADZONES {
            return Err(SimrigError::Protocol(
                "invalid Deadzones (0xA4) response".into(),
            ));
        }
        Ok(Deadzones {
            front: packet[2].min(MAX_DEADZONE_PERCENT),
            rear: packet[3].min(MAX_DEADZONE_PERCENT),
        })
    }

    fn require_report_mode(&self) -> Result<()> {
        if !self.caps.report_mode {
            return Err(SimrigError::UnsupportedCapability {
                device: self.info.name.clone(),
                capability: format!(
                    "report_mode requires firmware >= 0x{MIN_FW_REPORT_MODE:04X} (found 0x{:04X})",
                    self.info.bcd_device
                ),
            });
        }
        Ok(())
    }

    fn require_deadzones(&self) -> Result<()> {
        if !self.caps.deadzones {
            return Err(SimrigError::UnsupportedCapability {
                device: self.info.name.clone(),
                capability: format!(
                    "deadzones require firmware >= 0x{MIN_FW_DEADZONES:04X} (found 0x{:04X})",
                    self.info.bcd_device
                ),
            });
        }
        Ok(())
    }

    fn query_config(&mut self, query: [u8; 2], expected_cmd: u8) -> Result<[u8; 65]> {
        self.transport.write(&query)?;
        let mut buf = [0u8; 65];
        for _ in 0..32 {
            let n = self.transport.read_timeout(&mut buf, 25)?;
            if n >= 4 && buf[0] == REPORT_ID_CONFIG && buf[1] == expected_cmd {
                return Ok(buf);
            }
        }
        Err(SimrigError::Protocol(format!(
            "timed out waiting for HB-S config reply 0x{expected_cmd:02X}"
        )))
    }
}

impl HandbrakeDevice for PxnHbsDevice {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn capabilities(&self) -> &DeviceCapabilities {
        &self.caps
    }

    fn poll_input(&mut self, timeout_ms: i32) -> Result<Option<HandbrakeInputState>> {
        let mut buf = [0u8; 65];
        let n = self.transport.read_timeout(&mut buf, timeout_ms)?;
        if n == 0 {
            return Ok(None);
        }
        Self::parse_input_report(&buf[..n])
    }

    fn get_report_mode(&mut self) -> Result<ReportModeConfig> {
        self.require_report_mode()?;
        let pkt = self.query_config(Self::encode_get_report_mode(), CMD_GET_REPORT_MODE)?;
        Self::parse_report_mode_response(&pkt)
    }

    fn set_report_mode(&mut self, config: ReportModeConfig) -> Result<()> {
        self.require_report_mode()?;
        let pkt = Self::encode_set_report_mode(config)?;
        self.transport.write(&pkt)?;
        Ok(())
    }

    fn get_deadzones(&mut self) -> Result<Deadzones> {
        self.require_deadzones()?;
        let pkt = self.query_config(Self::encode_get_deadzones(), CMD_GET_DEADZONES)?;
        Self::parse_deadzones_response(&pkt)
    }

    fn set_deadzones(&mut self, deadzones: Deadzones) -> Result<()> {
        self.require_deadzones()?;
        let pkt = Self::encode_set_deadzones(deadzones)?;
        self.transport.write(&pkt)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simrig_core::HidEnumerator;
    use simrig_hid::{SimFirmware, SimulatedEnumerator};

    #[test]
    fn packet_encodings_match_verified_protocol() {
        let mode_pkt = PxnHbsDevice::encode_set_report_mode(ReportModeConfig {
            mode: ReportMode::Button,
            threshold: 75,
        })
        .unwrap();
        assert_eq!(mode_pkt, [0x02, 0xA1, 0x02, 75]);
        assert_eq!(PxnHbsDevice::encode_get_report_mode(), [0x02, 0xA2]);

        let dz_pkt = PxnHbsDevice::encode_set_deadzones(Deadzones { front: 3, rear: 7 }).unwrap();
        assert_eq!(dz_pkt, [0x02, 0xA3, 3, 7]);
        assert_eq!(PxnHbsDevice::encode_get_deadzones(), [0x02, 0xA4]);
    }

    #[test]
    fn bounds_validation_rejects_out_of_range() {
        assert!(PxnHbsDevice::encode_set_report_mode(ReportModeConfig {
            mode: ReportMode::Linear,
            threshold: 101,
        })
        .is_err());

        assert!(PxnHbsDevice::encode_set_deadzones(Deadzones { front: 11, rear: 0 }).is_err());
        assert!(PxnHbsDevice::encode_set_deadzones(Deadzones { front: 0, rear: 11 }).is_err());
    }

    #[test]
    fn input_report_decoding() {
        let pkt = [0x01, 0x01, 0xFF, 0x7F]; // 0x7FFF = 32767, button pressed
        let state = PxnHbsDevice::parse_input_report(&pkt).unwrap().unwrap();
        assert_eq!(state.axis_raw, 0x7FFF);
        assert!(state.button_pressed);
        assert!((state.axis_percent - 50.0).abs() < 0.01);
    }

    #[test]
    fn firmware_feature_gating() {
        let c9 = PxnHbsDevice::capabilities_for_firmware(0x0009);
        assert!(c9.live_input);
        assert!(!c9.report_mode);
        assert!(!c9.deadzones);

        let c10 = PxnHbsDevice::capabilities_for_firmware(0x000A);
        assert!(c10.report_mode);
        assert!(!c10.deadzones);

        let c11 = PxnHbsDevice::capabilities_for_firmware(0x000B);
        assert!(c11.report_mode);
        assert!(c11.deadzones);
    }

    #[test]
    fn simulated_v11_roundtrip() {
        let enumerator = SimulatedEnumerator::new(SimFirmware::V11);
        let list = enumerator.enumerate().unwrap();
        let transport = enumerator.open_path(&list[0].path).unwrap();
        let mut dev = PxnHbsDevice::new(transport);

        let target_mode = ReportModeConfig {
            mode: ReportMode::Button,
            threshold: 62,
        };
        dev.set_report_mode(target_mode).unwrap();
        assert_eq!(dev.get_report_mode().unwrap(), target_mode);

        let target_dz = Deadzones { front: 4, rear: 6 };
        dev.set_deadzones(target_dz).unwrap();
        assert_eq!(dev.get_deadzones().unwrap(), target_dz);

        assert!(dev.poll_input(10).unwrap().is_some());
    }

    #[test]
    fn simulated_v10_rejects_deadzones() {
        let enumerator = SimulatedEnumerator::new(SimFirmware::V10);
        let list = enumerator.enumerate().unwrap();
        let transport = enumerator.open_path(&list[0].path).unwrap();
        let mut dev = PxnHbsDevice::new(transport);

        assert!(dev.get_deadzones().is_err());
        assert!(dev.set_deadzones(Deadzones { front: 1, rear: 1 }).is_err());
        assert!(dev.get_report_mode().is_ok());
    }
}
