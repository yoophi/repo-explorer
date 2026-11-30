use crate::domain::{
    CatalogRoot, CatalogStore, RepositoryApp, RepositoryMetadata, RepositoryRecord,
    RepositoryScanProgress,
};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_SCAN_DEPTH: usize = 4;

pub trait CatalogRepository {
    fn load(&self) -> io::Result<CatalogStore>;

    fn update(&self, change: impl FnOnce(&mut CatalogStore) -> io::Result<()>) -> io::Result<()>;
}

pub trait RepositoryWorkspace {
    fn resolve_directory(&self, path: &str) -> io::Result<PathBuf>;
    fn is_repository(&self, path: &Path) -> bool;

    fn discover(
        &self,
        root: &Path,
        max_depth: usize,
        progress: &mut dyn FnMut(RepositoryScanProgress),
    ) -> io::Result<Vec<PathBuf>>;

    fn inspect(
        &self,
        paths: Vec<String>,
        last_seen_at: u64,
        progress: &mut dyn FnMut(RepositoryScanProgress),
        found: &mut dyn FnMut(RepositoryRecord),
    ) -> io::Result<Vec<RepositoryRecord>>;

    fn save_metadata(&self, path: &Path, metadata: &RepositoryMetadata) -> io::Result<()>;
}

pub trait DesktopActions {
    fn open(&self, path: &Path, app: RepositoryApp) -> Result<(), String>;
    fn copy(&self, text: &str) -> Result<(), String>;
}

pub struct RepositoryService<C, W> {
    catalog: C,
    workspace: W,
}

impl<C: CatalogRepository, W: RepositoryWorkspace> RepositoryService<C, W> {
    pub fn new(catalog: C, workspace: W) -> Self {
        Self { catalog, workspace }
    }

    pub fn list(&self) -> io::Result<Vec<RepositoryRecord>> {
        self.inspect_catalog(0)
    }

    pub fn scan(
        &self,
        root_path: &str,
        max_depth: usize,
        mut progress: impl FnMut(RepositoryScanProgress),
        mut found: impl FnMut(RepositoryRecord),
    ) -> io::Result<Vec<RepositoryRecord>> {
        let root = self.workspace.resolve_directory(root_path)?;
        let now = unix_timestamp();
        progress(RepositoryScanProgress {
            phase: "started",
            current_path: Some(root.to_string_lossy().into_owned()),
            visited_directories: 0,
            discovered_repositories: 0,
            message: Some("Starting repository scan".into()),
        });

        let discovered = self.workspace.discover(&root, max_depth, &mut progress)?;
        let paths: Vec<_> = discovered
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        self.catalog.update(|store| {
            let entry = CatalogRoot {
                path: root.to_string_lossy().into_owned(),
                max_depth,
                last_scanned_at: now,
            };
            if let Some(root) = store.roots.iter_mut().find(|root| root.path == entry.path) {
                *root = entry;
            } else {
                store.roots.push(entry);
            }
            merge_paths(store, paths.iter().cloned());
            Ok(())
        })?;

        let repositories = self
            .workspace
            .inspect(paths, now, &mut progress, &mut found)?;
        progress(RepositoryScanProgress {
            phase: "finished",
            current_path: None,
            visited_directories: 0,
            discovered_repositories: repositories.len(),
            message: Some("Repository scan finished".into()),
        });
        Ok(repositories)
    }

    pub fn update_metadata(
        &self,
        repository_id: &str,
        mut metadata: RepositoryMetadata,
    ) -> io::Result<RepositoryRecord> {
        let path = repository_path(&self.workspace, repository_id)?;
        metadata.description = metadata.description.trim().to_owned();
        metadata.tags = metadata
            .tags
            .into_iter()
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty())
            .collect();
        metadata.tags.sort();
        metadata.tags.dedup();

        let id = path.to_string_lossy().into_owned();
        self.catalog.update(|store| {
            self.workspace.save_metadata(&path, &metadata)?;
            merge_paths(store, [id.clone()]);
            Ok(())
        })?;
        self.inspect_catalog(unix_timestamp())?
            .into_iter()
            .find(|repository| repository.id == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Repository not found: {id}"),
                )
            })
    }

    fn inspect_catalog(&self, last_seen_at: u64) -> io::Result<Vec<RepositoryRecord>> {
        let store = self.catalog.load()?;
        self.workspace.inspect(
            store.repository_paths,
            last_seen_at,
            &mut |_| {},
            &mut |_| {},
        )
    }
}

pub fn open_repository(
    workspace: &impl RepositoryWorkspace,
    desktop: &impl DesktopActions,
    repository_id: &str,
    app: RepositoryApp,
) -> Result<(), String> {
    let path = repository_path(workspace, repository_id).map_err(|error| error.to_string())?;
    desktop.open(&path, app)
}

pub fn copy_repository_path(
    workspace: &impl RepositoryWorkspace,
    desktop: &impl DesktopActions,
    repository_id: &str,
) -> Result<(), String> {
    let path = repository_path(workspace, repository_id).map_err(|error| error.to_string())?;
    desktop.copy(&path.to_string_lossy())
}

fn repository_path(workspace: &impl RepositoryWorkspace, id: &str) -> io::Result<PathBuf> {
    let path = workspace.resolve_directory(id)?;
    if workspace.is_repository(&path) {
        Ok(path)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Path is not a git repository: {}", path.display()),
        ))
    }
}

fn merge_paths(store: &mut CatalogStore, paths: impl IntoIterator<Item = String>) {
    store.repository_paths.extend(paths);
    store.repository_paths.sort();
    store.repository_paths.dedup();
}

fn unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}
