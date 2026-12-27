use thiserror::Error;

pub type Result<T> = std::result::Result<T, SimrigError>;

#[derive(Debug, Error)]
pub enum SimrigError {
    #[error("device not found: {0}")]
    DeviceNotFound(String),

    #[error("permission denied opening {path}: {reason}")]
    PermissionDenied { path: String, reason: String },

    #[error("unsupported capability for {device}: {capability}")]
    UnsupportedCapability { device: String, capability: String },

    #[error("invalid parameter {name}={value} (expected {expected})")]
    InvalidParameter {
        name: &'static str,
        value: String,
        expected: &'static str,
    },

    #[error("HID transport error: {0}")]
    Transport(String),

    #[error("protocol error: {0}")]
    Protocol(String),

    #[error("profile error: {0}")]
    Profile(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
