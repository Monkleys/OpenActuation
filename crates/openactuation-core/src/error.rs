use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Error {
    #[error("no supported keyboard is connected")]
    NotFound,
    #[error("the keyboard was disconnected: {0}")]
    Disconnected(String),
    #[error("no permission to use the keyboard: {0}")]
    PermissionDenied(String),
    #[error("keyboard error: {0}")]
    Device(String),
    #[error("invalid settings: {0}")]
    InvalidSettings(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
