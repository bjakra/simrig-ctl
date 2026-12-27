use crate::capabilities::DeviceCapabilities;
use crate::device::DeviceInfo;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidrawNodeStatus {
    pub path: String,
    pub readable: bool,
    pub writable: bool,
    pub mode_octal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedDeviceDiag {
    pub info: DeviceInfo,
    pub capabilities: Option<DeviceCapabilities>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsReport {
    pub secure_boot_compatible: bool,
    pub backend: String,
    pub devices: Vec<DetectedDeviceDiag>,
    pub hidraw_nodes: Vec<HidrawNodeStatus>,
    pub recommendations: Vec<String>,
}

impl DiagnosticsReport {
    pub fn collect(devices: Vec<DetectedDeviceDiag>) -> Self {
        let hidraw_nodes = scan_hidraw_nodes();
        let mut recommendations = Vec::new();

        let has_inaccessible = hidraw_nodes.iter().any(|n| !n.readable || !n.writable);
        if has_inaccessible {
            recommendations.push(
                "Some /dev/hidraw* nodes are not readable/writable by the current user. \
                 Install data/udev/70-simrig-ctl.rules to /etc/udev/rules.d/ and run: \
                 sudo udevadm control --reload-rules && sudo udevadm trigger"
                    .to_string(),
            );
        }
        if devices.is_empty() {
            recommendations.push(
                "No supported sim-racing devices detected. Connect your PXN HB-S (11ff:a701) \
                 or use --simulate v11 to test without hardware."
                    .to_string(),
            );
        }

        Self {
            secure_boot_compatible: true,
            backend: "hidapi (hidraw userspace)".to_string(),
            devices,
            hidraw_nodes,
            recommendations,
        }
    }

    pub fn format_human(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Backend: {}\n", self.backend));
        out.push_str(&format!(
            "Secure Boot Compatible: {} (no custom kernel modules)\n",
            self.secure_boot_compatible
        ));
        out.push_str(&format!(
            "Detected Supported Devices: {}\n",
            self.devices.len()
        ));
        for d in &self.devices {
            out.push_str(&format!(
                "  - {} [{}] bcdDevice=0x{:04X} path={} simulated={}\n",
                d.info.name, d.info.id, d.info.bcd_device, d.info.path, d.info.simulated
            ));
            if let Some(caps) = &d.capabilities {
                out.push_str(&format!(
                    "    capabilities: live_input={} report_mode={} deadzones={} calibration={}\n",
                    caps.live_input, caps.report_mode, caps.deadzones, caps.manual_calibration
                ));
            }
        }
        out.push_str(&format!(
            "Host /dev/hidraw* Nodes: {}\n",
            self.hidraw_nodes.len()
        ));
        for n in &self.hidraw_nodes {
            out.push_str(&format!(
                "  - {} mode={} read={} write={}\n",
                n.path, n.mode_octal, n.readable, n.writable
            ));
        }
        if !self.recommendations.is_empty() {
            out.push_str("Recommendations:\n");
            for r in &self.recommendations {
                out.push_str(&format!("  * {r}\n"));
            }
        }
        out
    }
}

fn scan_hidraw_nodes() -> Vec<HidrawNodeStatus> {
    let mut nodes = Vec::new();
    let dev_dir = Path::new("/dev");
    let Ok(entries) = fs::read_dir(dev_dir) else {
        return nodes;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.starts_with("hidraw") {
            continue;
        }
        let path = entry.path();
        let mode_octal = fs::metadata(&path)
            .map(|m| format!("{:o}", m.mode() & 0o777))
            .unwrap_or_else(|_| "???".into());
        let readable = fs::OpenOptions::new().read(true).open(&path).is_ok();
        let writable = fs::OpenOptions::new().write(true).open(&path).is_ok();
        nodes.push(HidrawNodeStatus {
            path: path.display().to_string(),
            readable,
            writable,
            mode_octal,
        });
    }
    nodes.sort_by(|a, b| a.path.cmp(&b.path));
    nodes
}
