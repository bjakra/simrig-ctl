use crate::device::{DeviceInfo, HandbrakeInputState};
use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ReportMode {
    Linear = 1,
    Button = 2,
}

impl ReportMode {
    pub fn from_u8(val: u8) -> Option<Self> {
        match val {
            1 => Some(Self::Linear),
            2 => Some(Self::Button),
            _ => None,
        }
    }
}

impl fmt::Display for ReportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Linear => write!(f, "Linear"),
            Self::Button => write!(f, "Button"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportModeConfig {
    pub mode: ReportMode,
    /// Trigger threshold percentage (`0..=100`) used in Button mode.
    pub threshold: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deadzones {
    /// Front (start) deadzone percentage (`0..=10` for PXN HB-S).
    pub front: u8,
    /// Rear (end) deadzone percentage (`0..=10` for PXN HB-S).
    pub rear: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    pub live_input: bool,
    pub report_mode: bool,
    pub trigger_threshold: bool,
    pub threshold_range: (u8, u8),
    pub deadzones: bool,
    pub deadzone_range: (u8, u8),
    pub manual_calibration: bool,
    pub response_curves: bool,
}

/// Vendor-agnostic contract for handbrake devices.
///
/// The GUI and CLI interact exclusively through this trait and [`DeviceCapabilities`],
/// allowing new manufacturers (e.g. Logitech RS) to be added without UI changes.
pub trait HandbrakeDevice: Send {
    fn info(&self) -> &DeviceInfo;
    fn capabilities(&self) -> &DeviceCapabilities;

    /// Poll for the latest input report (non-blocking or short timeout).
    fn poll_input(&mut self, timeout_ms: i32) -> Result<Option<HandbrakeInputState>>;

    /// Query the current report mode and trigger threshold from the device.
    fn get_report_mode(&mut self) -> Result<ReportModeConfig>;

    /// Write report mode and trigger threshold to the device.
    fn set_report_mode(&mut self, config: ReportModeConfig) -> Result<()>;

    /// Query front/rear deadzones from the device.
    fn get_deadzones(&mut self) -> Result<Deadzones>;

    /// Write front/rear deadzones to the device.
    fn set_deadzones(&mut self, deadzones: Deadzones) -> Result<()>;
}
