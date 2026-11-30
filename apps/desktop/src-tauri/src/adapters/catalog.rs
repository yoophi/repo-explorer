use crate::application::CatalogRepository;
use crate::domain::CatalogStore;
use fs2::FileExt;
use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub struct JsonCatalog {
    path: PathBuf,
}

impl JsonCatalog {
    pub fn in_directory(directory: PathBuf) -> Self {
        Self {
            path: directory.join("repositories.json"),
        }
    }
}

impl CatalogRepository for JsonCatalog {
    fn load(&self) -> io::Result<CatalogStore> {
        match File::open(&self.path) {
            Ok(file) => Ok(serde_json::from_reader(file)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(CatalogStore::default()),
            Err(error) => Err(error),
        }
    }

    fn update(&self, change: impl FnOnce(&mut CatalogStore) -> io::Result<()>) -> io::Result<()> {
        fs::create_dir_all(self.path.parent().expect("catalog parent"))?;
        // This file stays in place while the catalog itself is atomically replaced.
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.path.with_extension("lock"))?;
        FileExt::lock_exclusive(&lock)?;
        let mut store = self.load()?;
        change(&mut store)?;
        write_json(&self.path, &store)
    }
}

pub(super) fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(path.parent().expect("JSON file parent"))?;
    serde_json::to_writer_pretty(file.as_file_mut(), value)?;
    file.flush()?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Barrier, thread};

    #[test]
    fn preserves_existing_and_concurrently_added_catalog_entries() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join("repositories.json"),
            r#"{"roots":[],"repositoryPaths":["/existing"]}"#,
        )
        .unwrap();

        let start = Barrier::new(2);
        thread::scope(|scope| {
            for path in ["/desktop-scan", "/tui-scan"] {
                let start = &start;
                let catalog = JsonCatalog::in_directory(directory.path().to_owned());
                scope.spawn(move || {
                    start.wait();
                    catalog
                        .update(|store| {
                            store.repository_paths.push(path.into());
                            Ok(())
                        })
                        .unwrap();
                });
            }
        });

        let catalog = JsonCatalog::in_directory(directory.path().to_owned());
        let mut paths = catalog.load().unwrap().repository_paths;
        paths.sort();
        assert_eq!(paths, ["/desktop-scan", "/existing", "/tui-scan"]);
    }
}
