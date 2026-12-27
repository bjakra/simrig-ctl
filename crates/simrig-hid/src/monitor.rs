use simrig_core::{DeviceInfo, HidEnumerator, Result};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceEvent {
    Connected(DeviceInfo),
    Disconnected(DeviceInfo),
}

/// Stateful hotplug tracker that compares successive HID enumerations.
pub struct HotplugMonitor {
    known: HashMap<String, DeviceInfo>,
}

impl HotplugMonitor {
    pub fn new() -> Self {
        Self {
            known: HashMap::new(),
        }
    }

    pub fn poll(&mut self, enumerator: &dyn HidEnumerator) -> Result<Vec<DeviceEvent>> {
        let current_list = enumerator.enumerate()?;
        let mut current_map: HashMap<String, DeviceInfo> = HashMap::new();
        for info in current_list {
            current_map.insert(info.path.clone(), info);
        }

        let mut events = Vec::new();
        for (path, info) in &current_map {
            if !self.known.contains_key(path) {
                events.push(DeviceEvent::Connected(info.clone()));
            }
        }
        for (path, info) in &self.known {
            if !current_map.contains_key(path) {
                events.push(DeviceEvent::Disconnected(info.clone()));
            }
        }
        self.known = current_map;
        Ok(events)
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let mut list: Vec<_> = self.known.values().cloned().collect();
        list.sort_by(|a, b| a.path.cmp(&b.path));
        list
    }
}

impl Default for HotplugMonitor {
    fn default() -> Self {
        Self::new()
    }
}
