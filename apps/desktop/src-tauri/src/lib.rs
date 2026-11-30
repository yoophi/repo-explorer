mod application;
#[cfg(feature = "desktop")]
mod desktop;
pub mod domain;
mod infrastructure;
pub mod terminal;
#[cfg(feature = "desktop")]
pub use desktop::run;
