use crate::logitech::rs::LogitechRsPlaceholder;
use crate::pxn::PxnHbsDevice;
use simrig_core::{DeviceId, DeviceInfo, HandbrakeDevice, HidEnumerator, Result, SimrigError};

/// Central registry mapping USB VID/PID pairs to concrete device drivers.
pub struct DeviceRegistry;

impl DeviceRegistry {
    pub fn is_supported(id: DeviceId) -> bool {
        id == PxnHbsDevice::ID || LogitechRsPlaceholder::is_supported_id(id)
    }

    pub fn open(
        enumerator: &dyn HidEnumerator,
        info: &DeviceInfo,
    ) -> Result<Box<dyn HandbrakeDevice>> {
        if info.id == PxnHbsDevice::ID {
            let transport = enumerator.open_path(&info.path)?;
            return Ok(Box::new(PxnHbsDevice::new(transport)));
        }
        if LogitechRsPlaceholder::is_supported_id(info.id) {
            return Ok(Box::new(LogitechRsPlaceholder::new(info.clone())));
        }
        Err(SimrigError::DeviceNotFound(format!(
            "unsupported device {} ({})",
            info.name, info.id
        )))
    }

    pub fn enumerate_supported(enumerator: &dyn HidEnumerator) -> Result<Vec<DeviceInfo>> {
        let all = enumerator.enumerate()?;
        Ok(all
            .into_iter()
            .filter(|d| Self::is_supported(d.id))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simrig_hid::{SimFirmware, SimulatedEnumerator};

    #[test]
    fn registry_recognizes_pxn_hbs() {
        assert!(DeviceRegistry::is_supported(DeviceId::new(0x11FF, 0xA701)));
        assert!(!DeviceRegistry::is_supported(DeviceId::new(0x046D, 0x0000)));

        let enumerator = SimulatedEnumerator::new(SimFirmware::V11);
        let supported = DeviceRegistry::enumerate_supported(&enumerator).unwrap();
        assert_eq!(supported.len(), 1);
        let dev = DeviceRegistry::open(&enumerator, &supported[0]).unwrap();
        assert_eq!(dev.info().id, DeviceId::new(0x11FF, 0xA701));
    }
}
