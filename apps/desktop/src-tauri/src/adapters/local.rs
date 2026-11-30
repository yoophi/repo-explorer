use crate::adapters::catalog::write_json;
use crate::application::RepositoryWorkspace;
use crate::domain::{
    GitStatusSummary, ReadmeContent, RepositoryMetadata, RepositoryRecord, RepositoryScanProgress,
};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

const METADATA_FILE_NAME: &str = ".repo-explorer.json";

pub struct LocalWorkspace;

impl RepositoryWorkspace for LocalWorkspace {
    fn resolve_directory(&self, path: &str) -> io::Result<PathBuf> {
        let path = normalize_path(path)?;
        if path.is_dir() {
            Ok(path)
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Path is not a directory: {}", path.display()),
            ))
        }
    }

    fn is_repository(&self, path: &Path) -> bool {
        is_git_repository(path)
    }

    fn discover(
        &self,
        root: &Path,
        max_depth: usize,
        progress: &mut dyn FnMut(RepositoryScanProgress),
    ) -> io::Result<Vec<PathBuf>> {
        discover_git_repositories_with_progress(root, max_depth, progress)
    }

    fn inspect(
        &self,
        paths: Vec<String>,
        last_seen_at: u64,
        progress: &mut dyn FnMut(RepositoryScanProgress),
        found: &mut dyn FnMut(RepositoryRecord),
    ) -> io::Result<Vec<RepositoryRecord>> {
        repositories_from_paths_with_progress_and_records(paths, last_seen_at, progress, found)
    }

    fn save_metadata(&self, path: &Path, metadata: &RepositoryMetadata) -> io::Result<()> {
        save_repository_metadata(path, metadata)
    }
}

#[derive(Debug)]
struct RepositoryInspection {
    path: PathBuf,
    git_dir: Option<PathBuf>,
    common_git_dir: Option<PathBuf>,
    origin_url: Option<String>,
    git_status: GitStatusSummary,
    readme: Option<ReadmeContent>,
    metadata: RepositoryMetadata,
}

#[cfg(test)]
fn repositories_from_paths(
    paths: Vec<String>,
    last_seen_at: u64,
) -> io::Result<Vec<RepositoryRecord>> {
    repositories_from_paths_with_progress_and_records(paths, last_seen_at, &mut |_| {}, &mut |_| {})
}

fn repositories_from_paths_with_progress_and_records(
    paths: Vec<String>,
    last_seen_at: u64,
    on_progress: &mut dyn FnMut(RepositoryScanProgress),
    on_repository: &mut dyn FnMut(RepositoryRecord),
) -> io::Result<Vec<RepositoryRecord>> {
    let inspections = inspect_repositories_with_progress(paths, on_progress)?;
    let parent_ids = worktree_parent_ids(&inspections);
    let mut repositories = Vec::new();

    for inspection in inspections {
        let path_string = inspection.path.to_string_lossy().to_string();
        let parent_id = parent_ids.get(&path_string).cloned();
        let name = inspection
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("repository")
            .to_string();
        let relative_path = shortest_relative_path(&inspection.path);
        let is_worktree = parent_id.is_some()
            || inspection
                .git_dir
                .as_ref()
                .zip(inspection.common_git_dir.as_ref())
                .map(|(git_dir, common_git_dir)| git_dir != common_git_dir)
                .unwrap_or(false);
        let metadata_path = inspection
            .path
            .join(METADATA_FILE_NAME)
            .to_string_lossy()
            .to_string();

        let repository = RepositoryRecord {
            id: path_string.clone(),
            name,
            path: path_string,
            relative_path,
            parent_id,
            is_worktree,
            origin_url: inspection.origin_url,
            git_status: inspection.git_status,
            readme: inspection.readme,
            metadata: inspection.metadata,
            metadata_path,
            last_seen_at,
        };

        on_repository(repository.clone());
        repositories.push(repository);
    }

    sort_repositories(&mut repositories);
    Ok(repositories)
}

fn inspect_repositories_with_progress(
    paths: Vec<String>,
    on_progress: &mut dyn FnMut(RepositoryScanProgress),
) -> io::Result<Vec<RepositoryInspection>> {
    let mut inspections = Vec::new();
    let total_paths = paths.len();

    for path in paths {
        let repository_path = match normalize_path(&path) {
            Ok(path) => path,
            Err(_) => continue,
        };

        if !is_git_repository(&repository_path) {
            continue;
        }

        on_progress(RepositoryScanProgress {
            phase: "inspecting",
            current_path: Some(repository_path.to_string_lossy().to_string()),
            visited_directories: 0,
            discovered_repositories: inspections.len() + 1,
            message: Some(format!(
                "Inspecting repository {} of {}",
                inspections.len() + 1,
                total_paths
            )),
        });

        inspections.push(RepositoryInspection {
            git_dir: git_path(&repository_path, "--git-dir"),
            common_git_dir: git_path(&repository_path, "--git-common-dir"),
            origin_url: git_output(&repository_path, ["config", "--get", "remote.origin.url"]),
            git_status: git_status_summary(&repository_path),
            readme: read_readme(&repository_path)?,
            metadata: load_repository_metadata(&repository_path)?,
            path: repository_path,
        });
    }

    Ok(inspections)
}

#[cfg(test)]
fn discover_git_repositories(root_path: &Path, max_depth: usize) -> io::Result<Vec<PathBuf>> {
    discover_git_repositories_with_progress(root_path, max_depth, |_| {})
}

fn discover_git_repositories_with_progress(
    root_path: &Path,
    max_depth: usize,
    mut on_progress: impl FnMut(RepositoryScanProgress),
) -> io::Result<Vec<PathBuf>> {
    let mut repositories = Vec::new();
    let mut pending = VecDeque::from([(root_path.to_path_buf(), 0)]);
    let mut visited_directories = 0;

    while let Some((path, depth)) = pending.pop_front() {
        visited_directories += 1;
        on_progress(RepositoryScanProgress {
            phase: "scanning",
            current_path: Some(path.to_string_lossy().to_string()),
            visited_directories,
            discovered_repositories: repositories.len(),
            message: None,
        });

        if is_git_repository(&path) {
            repositories.push(path.clone());
            on_progress(RepositoryScanProgress {
                phase: "found",
                current_path: Some(path.to_string_lossy().to_string()),
                visited_directories,
                discovered_repositories: repositories.len(),
                message: Some("Git repository found".into()),
            });
        }

        if depth >= max_depth {
            continue;
        }

        let entries = match fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => continue,
            Err(error) => return Err(error),
        };

        for entry in entries {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if !file_type.is_dir() {
                continue;
            }

            let child_path = entry.path();
            if should_skip_directory(&child_path) {
                continue;
            }

            pending.push_back((child_path, depth + 1));
        }
    }

    repositories.sort();
    repositories.dedup();
    Ok(repositories)
}

fn worktree_parent_ids(inspections: &[RepositoryInspection]) -> HashMap<String, String> {
    let mut main_repositories_by_common_git_dir = HashMap::new();

    for inspection in inspections {
        let Some(git_dir) = &inspection.git_dir else {
            continue;
        };
        let Some(common_git_dir) = &inspection.common_git_dir else {
            continue;
        };

        if git_dir == common_git_dir {
            main_repositories_by_common_git_dir.insert(
                common_git_dir.to_string_lossy().to_string(),
                inspection.path.to_string_lossy().to_string(),
            );
        }
    }

    inspections
        .iter()
        .filter_map(|inspection| {
            let git_dir = inspection.git_dir.as_ref()?;
            let common_git_dir = inspection.common_git_dir.as_ref()?;
            if git_dir == common_git_dir {
                return None;
            }

            let parent_id = main_repositories_by_common_git_dir
                .get(&common_git_dir.to_string_lossy().to_string())?;
            let repository_id = inspection.path.to_string_lossy().to_string();

            if parent_id == &repository_id {
                return None;
            }

            Some((repository_id, parent_id.clone()))
        })
        .collect()
}

fn git_path(repository_path: &Path, arg: &str) -> Option<PathBuf> {
    let value = git_output(
        repository_path,
        ["rev-parse", "--path-format=absolute", arg],
    )?;
    Some(PathBuf::from(value))
}

fn git_output<const N: usize>(repository_path: &Path, args: [&str; N]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repository_path)
        .args(args)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn git_status_summary(repository_path: &Path) -> GitStatusSummary {
    let uncommitted_changes = git_output(
        repository_path,
        ["status", "--porcelain=v1", "--untracked-files=normal"],
    )
    .map(|status| {
        status
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count()
    })
    .unwrap_or_default();

    let Some(upstream) = git_output(
        repository_path,
        [
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    ) else {
        return GitStatusSummary {
            uncommitted_changes,
            ..GitStatusSummary::default()
        };
    };

    let Some((behind, ahead)) = git_output(
        repository_path,
        ["rev-list", "--left-right", "--count", "@{upstream}...HEAD"],
    )
    .and_then(|output| parse_ahead_behind_counts(&output)) else {
        return GitStatusSummary {
            uncommitted_changes,
            has_upstream: true,
            ..GitStatusSummary::default()
        };
    };

    GitStatusSummary {
        uncommitted_changes,
        ahead,
        behind,
        has_upstream: !upstream.is_empty(),
    }
}

fn parse_ahead_behind_counts(output: &str) -> Option<(usize, usize)> {
    let mut counts = output.split_whitespace();
    let behind = counts.next()?.parse().ok()?;
    let ahead = counts.next()?.parse().ok()?;

    Some((behind, ahead))
}

fn read_readme(repository_path: &Path) -> io::Result<Option<ReadmeContent>> {
    let Some(readme_path) = find_readme(repository_path)? else {
        return Ok(None);
    };

    let mut content = fs::read_to_string(&readme_path)?;
    const MAX_README_BYTES: usize = 200_000;
    if content.len() > MAX_README_BYTES {
        let mut boundary = MAX_README_BYTES;
        while !content.is_char_boundary(boundary) {
            boundary -= 1;
        }
        content.truncate(boundary);
        content.push_str("\n\n[README truncated]");
    }

    Ok(Some(ReadmeContent {
        path: readme_path.to_string_lossy().to_string(),
        content,
    }))
}

fn find_readme(repository_path: &Path) -> io::Result<Option<PathBuf>> {
    let entries = fs::read_dir(repository_path)?;
    let mut candidates = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            if !file_type.is_file() {
                return None;
            }

            let file_name = entry.file_name();
            let file_name = file_name.to_string_lossy();
            if file_name.eq_ignore_ascii_case("readme")
                || file_name.to_ascii_lowercase().starts_with("readme.")
            {
                Some(entry.path())
            } else {
                None
            }
        })
        .collect::<Vec<_>>();

    candidates.sort_by_key(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.to_ascii_lowercase())
            .unwrap_or_default()
    });

    Ok(candidates.into_iter().next())
}

fn load_repository_metadata(repository_path: &Path) -> io::Result<RepositoryMetadata> {
    let path = repository_path.join(METADATA_FILE_NAME);
    if !path.exists() {
        return Ok(RepositoryMetadata::default());
    }

    let content = fs::read_to_string(path)?;
    serde_json::from_str(&content)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn save_repository_metadata(
    repository_path: &Path,
    metadata: &RepositoryMetadata,
) -> io::Result<()> {
    write_json(&repository_path.join(METADATA_FILE_NAME), metadata)
}

fn is_git_repository(path: &Path) -> bool {
    path.join(".git").exists()
}

fn should_skip_directory(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some(".git" | "node_modules" | "target" | "dist" | ".next" | ".turbo" | "storybook-static")
    )
}

fn normalize_path(path: &str) -> io::Result<PathBuf> {
    let path = PathBuf::from(path);
    if path.exists() {
        return path.canonicalize();
    }

    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!("Path does not exist: {}", path.display()),
    ))
}

fn shortest_relative_path(path: &Path) -> String {
    let Ok(current_dir) = std::env::current_dir() else {
        return path.to_string_lossy().to_string();
    };

    path.strip_prefix(&current_dir)
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.to_string_lossy().to_string())
}

fn sort_repositories(repositories: &mut [RepositoryRecord]) {
    repositories.sort_by(|left, right| {
        right
            .metadata
            .pinned
            .cmp(&left.metadata.pinned)
            .then_with(|| {
                left.path
                    .matches('/')
                    .count()
                    .cmp(&right.path.matches('/').count())
            })
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.path.cmp(&right.path))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use tempfile::tempdir;

    #[test]
    fn discovers_git_repositories_by_depth_and_skips_build_directories() {
        let temp_dir = tempdir().expect("create temp dir");
        let root = temp_dir.path();
        let first_repo = root.join("team").join("api");
        let second_repo = root.join("team").join("web");
        let skipped_repo = root.join("node_modules").join("dependency");

        fs::create_dir_all(first_repo.join(".git")).expect("create first repo");
        fs::create_dir_all(second_repo.join(".git")).expect("create second repo");
        fs::create_dir_all(skipped_repo.join(".git")).expect("create skipped repo");

        let repositories = discover_git_repositories(root, 3).expect("discover repositories");
        let repository_paths = repositories
            .iter()
            .map(|path| {
                path.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .to_string()
            })
            .collect::<BTreeSet<_>>();

        assert_eq!(
            repository_paths,
            BTreeSet::from(["team/api".into(), "team/web".into()])
        );
    }

    #[test]
    fn saves_and_loads_repository_metadata_in_repository_directory() {
        let temp_dir = tempdir().expect("create temp dir");
        let repository = temp_dir.path().join("repo");
        fs::create_dir_all(repository.join(".git")).expect("create repo");

        let metadata = RepositoryMetadata {
            description: "internal tool".into(),
            tags: vec!["infra".into(), "tool".into()],
            pinned: true,
        };

        save_repository_metadata(&repository, &metadata).expect("save metadata");
        let loaded = load_repository_metadata(&repository).expect("load metadata");
        let metadata_path = repository.join(METADATA_FILE_NAME);

        assert!(metadata_path.exists());
        assert_eq!(loaded.description, "internal tool");
        assert_eq!(loaded.tags, vec!["infra", "tool"]);
        assert!(loaded.pinned);
    }

    #[test]
    fn reads_readme_when_present() {
        let temp_dir = tempdir().expect("create temp dir");
        let repository = temp_dir.path().join("repo");
        fs::create_dir_all(repository.join(".git")).expect("create repo");
        fs::write(repository.join("README.md"), "# Repo\n\nDetails").expect("write readme");

        let readme = read_readme(&repository)
            .expect("read readme")
            .expect("readme exists");

        assert!(readme.path.ends_with("README.md"));
        assert_eq!(readme.content, "# Repo\n\nDetails");
    }

    #[test]
    fn summarizes_uncommitted_git_changes() {
        let temp_dir = tempdir().expect("create temp dir");
        let repository = temp_dir.path().join("repo");

        run_git(temp_dir.path(), ["init", "repo"]);
        run_git(&repository, ["config", "user.email", "test@example.com"]);
        run_git(&repository, ["config", "user.name", "Test User"]);
        fs::write(repository.join("README.md"), "# Repo").expect("write readme");
        run_git(&repository, ["add", "README.md"]);
        run_git(&repository, ["commit", "-m", "initial"]);

        fs::write(repository.join("README.md"), "# Repo\n\nChanged").expect("modify readme");
        fs::write(
            repository.join("repo-explorer-status-fixture.txt"),
            "fixture",
        )
        .expect("write fixture");
        run_git(&repository, ["add", "repo-explorer-status-fixture.txt"]);

        let status = git_status_summary(&repository);

        assert_eq!(status.uncommitted_changes, 2);
        assert_eq!(status.ahead, 0);
        assert_eq!(status.behind, 0);
        assert!(!status.has_upstream);
    }

    #[test]
    fn inspects_origin_readme_and_metadata() {
        let temp_dir = tempdir().expect("create temp dir");
        let repository = temp_dir.path().join("repo");
        run_git(temp_dir.path(), ["init", "repo"]);
        run_git(
            &repository,
            ["remote", "add", "origin", "git@github.com:yoophi/repo.git"],
        );
        fs::write(repository.join("README.md"), "# Repo").expect("write readme");
        save_repository_metadata(
            &repository,
            &RepositoryMetadata {
                description: "metadata description".into(),
                tags: vec!["meta".into()],
                pinned: false,
            },
        )
        .expect("save metadata");

        let repositories = repositories_from_paths(
            vec![repository
                .canonicalize()
                .unwrap()
                .to_string_lossy()
                .to_string()],
            123,
        )
        .expect("inspect repositories");
        let repository = repositories.first().expect("repository");

        assert_eq!(
            repository.origin_url.as_deref(),
            Some("git@github.com:yoophi/repo.git")
        );
        assert_eq!(
            repository
                .readme
                .as_ref()
                .map(|readme| readme.content.as_str()),
            Some("# Repo")
        );
        assert_eq!(repository.metadata.description, "metadata description");
        assert_eq!(repository.last_seen_at, 123);
    }

    #[test]
    fn assigns_linked_worktree_to_main_repository_parent() {
        let temp_dir = tempdir().expect("create temp dir");
        let main_repo = temp_dir.path().join("main");
        let linked_worktree = temp_dir.path().join("feature");

        run_git(temp_dir.path(), ["init", "main"]);
        run_git(&main_repo, ["config", "user.email", "test@example.com"]);
        run_git(&main_repo, ["config", "user.name", "Test User"]);
        fs::write(main_repo.join("README.md"), "# Main").expect("write readme");
        run_git(&main_repo, ["add", "README.md"]);
        run_git(&main_repo, ["commit", "-m", "initial"]);
        run_git(&main_repo, ["worktree", "add", "../feature"]);

        let main_repo = main_repo.canonicalize().unwrap();
        let linked_worktree = linked_worktree.canonicalize().unwrap();
        let repositories = repositories_from_paths(
            vec![
                main_repo.to_string_lossy().to_string(),
                linked_worktree.to_string_lossy().to_string(),
            ],
            456,
        )
        .expect("inspect repositories");

        let worktree = repositories
            .iter()
            .find(|repository| repository.path == linked_worktree.to_string_lossy())
            .expect("worktree");

        assert!(worktree.is_worktree);
        assert_eq!(
            worktree.parent_id.as_deref(),
            Some(main_repo.to_string_lossy().as_ref())
        );
    }

    fn run_git<const N: usize>(cwd: &Path, args: [&str; N]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(cwd)
            .args(args)
            .output()
            .expect("run git");

        assert!(
            output.status.success(),
            "git command failed: {}\nstdout: {}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
