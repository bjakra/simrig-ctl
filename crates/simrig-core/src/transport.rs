use crate::device::DeviceInfo;
use crate::error::Result;

/// Abstraction over a single opened HID device (real `hidraw` or simulated).
pub trait HidTransport: Send {
    fn device_info(&self) -> &DeviceInfo;
    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize>;
    fn write(&mut self, data: &[u8]) -> Result<usize>;
}

/// Abstraction over HID device discovery and opening.
pub trait HidEnumerator: Send + Sync {
    fn enumerate(&self) -> Result<Vec<DeviceInfo>>;
    fn open_path(&self, path: &str) -> Result<Box<dyn HidTransport>>;
}
