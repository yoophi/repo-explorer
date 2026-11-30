pub mod adapters;
pub mod application;
pub mod domain;

#[cfg(feature = "desktop")]
pub use adapters::tauri::run;
