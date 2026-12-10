pub mod app;
pub mod assets;
pub mod autostart;
pub mod control;
pub mod gui;
pub mod logger;
pub mod monitor;
pub mod paths;
pub mod platform;
#[cfg(target_os = "linux")]
pub mod setup;
#[cfg(windows)]
mod win;
