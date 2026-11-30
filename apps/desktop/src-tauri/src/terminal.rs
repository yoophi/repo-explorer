//! Standalone terminal entry points backed by the desktop catalog and inspector.
use crate::{
    application::{self, ProgressSink, RepositoryInspector},
    domain::*,
    infrastructure::{FilesystemGitInspector, JsonCatalog, JsonMetadata},
};
use explorer_scan_job::ScanRegistry;
use std::{
    io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub const DEFAULT_SCAN_DEPTH: usize = 4;
pub struct RepositoryService(PathBuf);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

struct Progress<F>(F);
impl<F: FnMut(RepositoryScanProgress)> ProgressSink for Progress<F> {
    fn emit(&mut self, event: RepositoryScanProgress) {
        (self.0)(event);
    }
    fn emit_item(&mut self, _: RepositoryRecord) {}
    fn wants_items(&self) -> bool {
        false
    }
}

pub fn repository_path(id: &str) -> Result<PathBuf, String> {
    let path = FilesystemGitInspector
        .normalize_path(id)
        .map_err(|e| e.to_string())?;
    if FilesystemGitInspector.is_git_repository(&path) {
        Ok(path)
    } else {
        Err(format!("Repository not found: {id}"))
    }
}

impl RepositoryService {
    pub fn new(path: PathBuf) -> Self {
        Self(path)
    }
    fn catalog(&self) -> JsonCatalog<impl Fn() -> io::Result<PathBuf> + '_> {
        JsonCatalog::new(|| Ok(self.0.clone()))
    }
    pub fn list(&self) -> io::Result<Vec<RepositoryRecord>> {
        application::list_repositories(&self.catalog(), &FilesystemGitInspector)
    }
    pub fn scan(
        &self,
        root: &str,
        depth: usize,
        progress: impl FnMut(RepositoryScanProgress),
    ) -> io::Result<Vec<RepositoryRecord>> {
        let registry = ScanRegistry::default();
        let id = String::from("tui");
        let guard = registry.register(id.clone()).expect("new scan registry");
        let request = ScanRepositoriesRequest {
            scan_id: id,
            root_path: root.into(),
            max_depth: Some(depth),
        };
        let work = application::run_scan(
            &FilesystemGitInspector,
            &mut Progress(progress),
            &request,
            &guard.token(),
            now,
        )?;
        application::commit_scan(&self.catalog(), &work)?;
        Ok(work.repositories)
    }
    pub fn update_metadata(
        &self,
        id: &str,
        metadata: RepositoryMetadata,
    ) -> io::Result<RepositoryRecord> {
        application::update_metadata(
            &FilesystemGitInspector,
            &self.catalog(),
            &JsonMetadata,
            UpdateRepositoryMetadataRequest {
                repository_id: id.into(),
                description: metadata.description,
                tags: metadata.tags,
                pinned: metadata.pinned,
            },
            now,
        )
        .map_err(io::Error::other)
    }
}
