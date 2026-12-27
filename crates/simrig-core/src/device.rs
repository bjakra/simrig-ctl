use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceId {
    pub vid: u16,
    pub pid: u16,
}

impl DeviceId {
    pub const fn new(vid: u16, pid: u16) -> Self {
        Self { vid, pid }
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04x}:{:04x}", self.vid, self.pid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub name: String,
    pub manufacturer: String,
    pub serial: Option<String>,
    pub path: String,
    /// USB `bcdDevice` firmware version (e.g. `0x000B` = 11).
    pub bcd_device: u16,
    pub simulated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HandbrakeInputState {
    pub axis_raw: u16,
    pub axis_percent: f32,
    pub button_pressed: bool,
}

impl HandbrakeInputState {
    pub fn from_raw(axis_raw: u16, button_pressed: bool) -> Self {
        Self {
            axis_raw,
            axis_percent: (f32::from(axis_raw) * 100.0) / 65535.0,
            button_pressed,
        }
    }
}
