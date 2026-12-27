use simrig_core::{
    Deadzones, DeviceCapabilities, DeviceId, DeviceInfo, HandbrakeDevice, HandbrakeInputState,
    ReportModeConfig, Result, SimrigError,
};

/// Logitech USB Vendor ID (`0x046D`).
pub const LOGITECH_VID: u16 = 0x046D;

/// Placeholder for future Logitech RS Shifter & Handbrake / RS peripheral support.
///
/// Protocol implementation is intentionally omitted until verified USB/HID
/// packet captures or reverse-engineered specifications are available.
pub struct LogitechRsPlaceholder {
    info: DeviceInfo,
    caps: DeviceCapabilities,
}

impl LogitechRsPlaceholder {
    pub fn new(info: DeviceInfo) -> Self {
        Self {
            info,
            caps: DeviceCapabilities {
                live_input: false,
                report_mode: false,
                trigger_threshold: false,
                threshold_range: (0, 0),
                deadzones: false,
                deadzone_range: (0, 0),
                manual_calibration: false,
                response_curves: false,
            },
        }
    }

    pub fn is_supported_id(_id: DeviceId) -> bool {
        false
    }
}

impl HandbrakeDevice for LogitechRsPlaceholder {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn capabilities(&self) -> &DeviceCapabilities {
        &self.caps
    }

    fn poll_input(&mut self, _timeout_ms: i32) -> Result<Option<HandbrakeInputState>> {
        Err(SimrigError::UnsupportedCapability {
            device: self.info.name.clone(),
            capability: "Logitech RS protocol not yet implemented".into(),
        })
    }

    fn get_report_mode(&mut self) -> Result<ReportModeConfig> {
        Err(SimrigError::UnsupportedCapability {
            device: self.info.name.clone(),
            capability: "report_mode".into(),
        })
    }

    fn set_report_mode(&mut self, _config: ReportModeConfig) -> Result<()> {
        Err(SimrigError::UnsupportedCapability {
            device: self.info.name.clone(),
            capability: "report_mode".into(),
        })
    }

    fn get_deadzones(&mut self) -> Result<Deadzones> {
        Err(SimrigError::UnsupportedCapability {
            device: self.info.name.clone(),
            capability: "deadzones".into(),
        })
    }

    fn set_deadzones(&mut self, _deadzones: Deadzones) -> Result<()> {
        Err(SimrigError::UnsupportedCapability {
            device: self.info.name.clone(),
            capability: "deadzones".into(),
        })
    }
}
