pub mod catalog;
pub mod local;
pub mod os;

#[cfg(feature = "desktop")]
pub(crate) mod tauri;
