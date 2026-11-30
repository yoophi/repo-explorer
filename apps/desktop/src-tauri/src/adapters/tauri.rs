use crate::adapters::{catalog::JsonCatalog, local::LocalWorkspace, os::SystemDesktop};
use crate::application::{open_repository, RepositoryService, DEFAULT_SCAN_DEPTH};
use crate::domain::{RepositoryApp, RepositoryMetadata, RepositoryRecord};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

const SCAN_PROGRESS_EVENT: &str = "repository_scan_progress";
const REPOSITORY_SCANNED_EVENT: &str = "repository_scanned";

#[derive(Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScanRepositoriesRequest {
    root_path: String,
    max_depth: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateRepositoryMetadataRequest {
    repository_id: String,
    description: String,
    tags: Vec<String>,
    pinned: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenRepositoryInTerminalRequest {
    repository_id: String,
    terminal_app: RepositoryApp,
}

fn service(app: &AppHandle) -> Result<RepositoryService<JsonCatalog, LocalWorkspace>, String> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    Ok(RepositoryService::new(
        JsonCatalog::in_directory(directory),
        LocalWorkspace,
    ))
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "repo-explorer",
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[tauri::command]
fn list_repositories(app: AppHandle) -> Result<Vec<RepositoryRecord>, String> {
    service(&app)?.list().map_err(|error| error.to_string())
}

#[tauri::command]
async fn scan_repositories(
    app: AppHandle,
    request: ScanRepositoriesRequest,
) -> Result<Vec<RepositoryRecord>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        service(&app)?
            .scan(
                &request.root_path,
                request.max_depth.unwrap_or(DEFAULT_SCAN_DEPTH),
                |progress| {
                    let _ = app.emit(SCAN_PROGRESS_EVENT, progress);
                },
                |repository| {
                    let _ = app.emit(REPOSITORY_SCANNED_EVENT, repository);
                },
            )
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn update_repository_metadata(
    app: AppHandle,
    request: UpdateRepositoryMetadataRequest,
) -> Result<RepositoryRecord, String> {
    service(&app)?
        .update_metadata(
            &request.repository_id,
            RepositoryMetadata {
                description: request.description,
                tags: request.tags,
                pinned: request.pinned,
            },
        )
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn open_repository_in_terminal(request: OpenRepositoryInTerminalRequest) -> Result<(), String> {
    open_repository(
        &LocalWorkspace,
        &SystemDesktop,
        &request.repository_id,
        request.terminal_app,
    )
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_repositories,
            scan_repositories,
            open_repository_in_terminal,
            update_repository_metadata
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
