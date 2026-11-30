use crate::application::DesktopActions;
use crate::domain::RepositoryApp;
use std::path::Path;

#[cfg(target_os = "macos")]
use std::{
    io::Write,
    process::{Command, Stdio},
};

pub struct SystemDesktop;

impl DesktopActions for SystemDesktop {
    #[cfg(target_os = "macos")]
    fn open(&self, path: &Path, app: RepositoryApp) -> Result<(), String> {
        let app_name = match app {
            RepositoryApp::Iterm2 => "iTerm",
            app => app.label(),
        };
        let output = Command::new("open")
            .args(["-a", app_name])
            .arg(path)
            .output()
            .map_err(|error| format!("Failed to open {}: {error}", app.label()))?;
        if output.status.success() {
            return Ok(());
        }

        let detail = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "Failed to open {} ({}): {}",
            app.label(),
            output.status,
            detail.trim()
        ))
    }

    #[cfg(not(target_os = "macos"))]
    fn open(&self, _path: &Path, _app: RepositoryApp) -> Result<(), String> {
        Err("Opening a selected app is only supported on macOS.".into())
    }

    #[cfg(target_os = "macos")]
    fn copy(&self, text: &str) -> Result<(), String> {
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("Failed to access the clipboard: {error}"))?;
        let written = child
            .stdin
            .take()
            .expect("piped clipboard input")
            .write_all(text.as_bytes());
        let status = child.wait().map_err(|error| error.to_string())?;
        written.map_err(|error| error.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("Failed to copy path: {status}"))
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn copy(&self, _text: &str) -> Result<(), String> {
        Err("The system clipboard in this TUI is only supported on macOS.".into())
    }
}
