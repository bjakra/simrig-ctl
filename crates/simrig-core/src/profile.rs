use crate::capabilities::{Deadzones, HandbrakeDevice, ReportModeConfig};
use crate::device::DeviceId;
use crate::error::{Result, SimrigError};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub name: String,
    pub device_id: DeviceId,
    pub report_mode: Option<ReportModeConfig>,
    pub deadzones: Option<Deadzones>,
}

impl DeviceProfile {
    /// Apply this profile to a connected device, respecting its runtime capabilities.
    pub fn apply_to(&self, dev: &mut dyn HandbrakeDevice) -> Result<()> {
        let caps = dev.capabilities().clone();
        if let Some(rm) = self.report_mode {
            if caps.report_mode {
                dev.set_report_mode(rm)?;
            }
        }
        if let Some(dz) = self.deadzones {
            if caps.deadzones {
                dev.set_deadzones(dz)?;
            }
        }
        Ok(())
    }
}

pub struct ProfileStore {
    dir: PathBuf,
}

impl ProfileStore {
    pub fn default_store() -> Result<Self> {
        let base = dirs::config_dir().ok_or_else(|| {
            SimrigError::Profile("could not determine XDG config directory".into())
        })?;
        Ok(Self::new(base.join("simrig-ctl").join("profiles")))
    }

    pub fn new(dir: impl AsRef<Path>) -> Self {
        Self {
            dir: dir.as_ref().to_path_buf(),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn validate_name(name: &str) -> Result<&str> {
        let trimmed = name.trim();
        if trimmed.is_empty()
            || !trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(SimrigError::Profile(format!(
                "invalid profile name '{name}': use ASCII letters, digits, '-' or '_'"
            )));
        }
        Ok(trimmed)
    }

    fn path_for(&self, name: &str) -> Result<PathBuf> {
        let valid = Self::validate_name(name)?;
        Ok(self.dir.join(format!("{valid}.json")))
    }

    pub fn save(&self, profile: &DeviceProfile) -> Result<PathBuf> {
        fs::create_dir_all(&self.dir)?;
        let path = self.path_for(&profile.name)?;
        let json = serde_json::to_string_pretty(profile)
            .map_err(|e| SimrigError::Profile(format!("serialize error: {e}")))?;
        fs::write(&path, json)?;
        Ok(path)
    }

    pub fn load(&self, name: &str) -> Result<DeviceProfile> {
        let path = self.path_for(name)?;
        if !path.exists() {
            return Err(SimrigError::Profile(format!("profile '{name}' not found")));
        }
        let data = fs::read_to_string(&path)?;
        serde_json::from_str(&data)
            .map_err(|e| SimrigError::Profile(format!("parse error in {}: {e}", path.display())))
    }

    pub fn list(&self) -> Result<Vec<DeviceProfile>> {
        if !self.dir.exists() {
            return Ok(Vec::new());
        }
        let mut profiles = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Ok(data) = fs::read_to_string(&path) {
                    if let Ok(p) = serde_json::from_str::<DeviceProfile>(&data) {
                        profiles.push(p);
                    }
                }
            }
        }
        profiles.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(profiles)
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        let path = self.path_for(name)?;
        if !path.exists() {
            return Err(SimrigError::Profile(format!("profile '{name}' not found")));
        }
        fs::remove_file(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::ReportMode;

    #[test]
    fn profile_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("simrig_prof_test_{}", std::process::id()));
        let store = ProfileStore::new(&tmp);
        let prof = DeviceProfile {
            name: "rally_stage".into(),
            device_id: DeviceId::new(0x11ff, 0xa701),
            report_mode: Some(ReportModeConfig {
                mode: ReportMode::Button,
                threshold: 45,
            }),
            deadzones: Some(Deadzones { front: 2, rear: 4 }),
        };
        store.save(&prof).unwrap();
        let loaded = store.load("rally_stage").unwrap();
        assert_eq!(loaded, prof);
        assert_eq!(store.list().unwrap().len(), 1);
        store.delete("rally_stage").unwrap();
        assert!(store.list().unwrap().is_empty());
        let _ = fs::remove_dir_all(&tmp);
    }
}
