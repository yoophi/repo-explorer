use repo_explorer_lib::domain::RepositoryRecord;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub(super) struct Row {
    pub repository: usize,
    pub depth: usize,
    pub parent_row: Option<usize>,
    pub has_children: bool,
}

pub(super) fn build(
    repositories: &[RepositoryRecord],
    query: &str,
    collapsed: &HashSet<String>,
) -> Vec<Row> {
    let indices: HashMap<_, _> = repositories
        .iter()
        .enumerate()
        .map(|(index, repository)| (repository.id.as_str(), index))
        .collect();
    let mut parents = vec![None; repositories.len()];
    let mut children = vec![Vec::new(); repositories.len()];
    let mut roots = Vec::new();
    let mut ordered: Vec<_> = (0..repositories.len()).collect();
    ordered.sort_by_cached_key(|&index| {
        let repo = &repositories[index];
        (!repo.metadata.pinned, repo.name.to_lowercase(), &repo.path)
    });

    for index in ordered {
        let repo = &repositories[index];
        let candidate = repo
            .parent_id
            .as_deref()
            .and_then(|id| indices.get(id).copied())
            .or_else(|| {
                Path::new(&repo.path)
                    .ancestors()
                    .skip(1)
                    .find_map(|ancestor| indices.get(ancestor.to_str()?).copied())
            });
        // A linked worktree can be a filesystem ancestor of its main repository.
        // Keep the combined filesystem/worktree hierarchy acyclic.
        let mut ancestor = candidate;
        let mut cyclic = false;
        while let Some(parent) = ancestor {
            if parent == index {
                cyclic = true;
                break;
            }
            ancestor = parents[parent];
        }

        if let Some(parent) = candidate.filter(|_| !cyclic) {
            parents[index] = Some(parent);
            children[parent].push(index);
        } else {
            roots.push(index);
        }
    }

    let mut visible = vec![query.is_empty(); repositories.len()];
    if !query.is_empty() {
        for (index, repo) in repositories.iter().enumerate() {
            if !matches(repo, query) {
                continue;
            }
            let mut ancestor = Some(index);
            while let Some(parent) = ancestor {
                if visible[parent] {
                    break;
                }
                visible[parent] = true;
                ancestor = parents[parent];
            }
        }
    }

    let mut rows = Vec::new();
    let mut stack: Vec<_> = roots
        .into_iter()
        .rev()
        .map(|index| (index, 0, None))
        .collect();
    while let Some((index, depth, parent_row)) = stack.pop() {
        if !visible[index] {
            continue;
        }
        let row_index = rows.len();
        let has_children = children[index].iter().any(|&child| visible[child]);
        rows.push(Row {
            repository: index,
            depth,
            parent_row,
            has_children,
        });
        if query.is_empty() && collapsed.contains(&repositories[index].id) {
            continue;
        }
        stack.extend(
            children[index]
                .iter()
                .rev()
                .map(|&child| (child, depth + 1, Some(row_index))),
        );
    }
    rows
}

fn matches(repo: &RepositoryRecord, query: &str) -> bool {
    [
        repo.name.as_str(),
        &repo.path,
        &repo.relative_path,
        repo.origin_url.as_deref().unwrap_or_default(),
        &repo.metadata.description,
    ]
    .into_iter()
    .chain(repo.metadata.tags.iter().map(String::as_str))
    .chain(repo.readme.as_ref().map(|readme| readme.content.as_str()))
    .any(|field| field.to_lowercase().contains(query))
}
