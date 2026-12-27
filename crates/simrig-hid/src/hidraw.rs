use hidapi::{HidApi, HidDevice, HidError};
use simrig_core::{DeviceId, DeviceInfo, HidEnumerator, HidTransport, Result, SimrigError};
use std::ffi::CString;

/// Linux userspace HIDRAW enumerator backed by `hidapi` (`linux-shared-hidraw`).
pub struct HidrawEnumerator;

impl HidrawEnumerator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for HidrawEnumerator {
    fn default() -> Self {
        Self::new()
    }
}

impl HidEnumerator for HidrawEnumerator {
    fn enumerate(&self) -> Result<Vec<DeviceInfo>> {
        let api = HidApi::new().map_err(map_hid_err)?;
        let mut out = Vec::new();
        for dev in api.device_list() {
            let path = dev.path().to_string_lossy().into_owned();
            out.push(DeviceInfo {
                id: DeviceId::new(dev.vendor_id(), dev.product_id()),
                name: dev
                    .product_string()
                    .unwrap_or("Unknown HID Device")
                    .to_string(),
                manufacturer: dev.manufacturer_string().unwrap_or("Unknown").to_string(),
                serial: dev.serial_number().map(ToString::to_string),
                path,
                bcd_device: dev.release_number(),
                simulated: false,
            });
        }
        Ok(out)
    }

    fn open_path(&self, path: &str) -> Result<Box<dyn HidTransport>> {
        let api = HidApi::new().map_err(map_hid_err)?;
        let c_path = CString::new(path)
            .map_err(|_| SimrigError::Transport(format!("invalid device path: {path}")))?;

        let matched_info = api
            .device_list()
            .find(|d| d.path().to_string_lossy() == path)
            .map(|dev| DeviceInfo {
                id: DeviceId::new(dev.vendor_id(), dev.product_id()),
                name: dev
                    .product_string()
                    .unwrap_or("Unknown HID Device")
                    .to_string(),
                manufacturer: dev.manufacturer_string().unwrap_or("Unknown").to_string(),
                serial: dev.serial_number().map(ToString::to_string),
                path: path.to_string(),
                bcd_device: dev.release_number(),
                simulated: false,
            })
            .ok_or_else(|| SimrigError::DeviceNotFound(path.to_string()))?;

        let device = api.open_path(&c_path).map_err(|e| map_open_err(path, e))?;
        device.set_blocking_mode(false).map_err(map_hid_err)?;

        Ok(Box::new(HidrawTransport {
            info: matched_info,
            device,
        }))
    }
}

struct HidrawTransport {
    info: DeviceInfo,
    device: HidDevice,
}

impl HidTransport for HidrawTransport {
    fn device_info(&self) -> &DeviceInfo {
        &self.info
    }

    fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize> {
        self.device
            .read_timeout(buf, timeout_ms)
            .map_err(map_hid_err)
    }

    fn write(&mut self, data: &[u8]) -> Result<usize> {
        self.device.write(data).map_err(map_hid_err)
    }
}

fn map_hid_err(err: HidError) -> SimrigError {
    SimrigError::Transport(err.to_string())
}

fn map_open_err(path: &str, err: HidError) -> SimrigError {
    let msg = err.to_string();
    let lower = msg.to_lowercase();
    if lower.contains("permission") || lower.contains("eacces") || lower.contains("open") {
        SimrigError::PermissionDenied {
            path: path.to_string(),
            reason: format!(
                "{msg}. Ensure udev rules (TAG+=\"uaccess\") are installed for this device."
            ),
        }
    } else {
        SimrigError::Transport(msg)
    }
}
