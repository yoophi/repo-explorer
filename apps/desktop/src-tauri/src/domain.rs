use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogStore {
    pub roots: Vec<CatalogRoot>,
    pub repository_paths: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRoot {
    pub path: String,
    pub max_depth: usize,
    pub last_scanned_at: u64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryMetadata {
    pub description: String,
    pub tags: Vec<String>,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryRecord {
    pub id: String,
    pub name: String,
    pub path: String,
    pub relative_path: String,
    pub parent_id: Option<String>,
    pub is_worktree: bool,
    pub origin_url: Option<String>,
    pub git_status: GitStatusSummary,
    pub readme: Option<ReadmeContent>,
    pub metadata: RepositoryMetadata,
    pub metadata_path: String,
    pub last_seen_at: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStatusSummary {
    pub uncommitted_changes: usize,
    pub ahead: usize,
    pub behind: usize,
    pub has_upstream: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadmeContent {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryScanProgress {
    pub phase: &'static str,
    pub current_path: Option<String>,
    pub visited_directories: usize,
    pub discovered_repositories: usize,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RepositoryApp {
    Finder,
    Terminal,
    Iterm2,
    Ghostty,
    Wezterm,
}

impl RepositoryApp {
    pub const ALL: [Self; 5] = [
        Self::Finder,
        Self::Terminal,
        Self::Iterm2,
        Self::Ghostty,
        Self::Wezterm,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Finder => "Finder",
            Self::Terminal => "Terminal",
            Self::Iterm2 => "iTerm2",
            Self::Ghostty => "Ghostty",
            Self::Wezterm => "WezTerm",
        }
    }
}
