import { useQuery } from "@tanstack/react-query";
import { FolderGit2, GitBranch } from "lucide-react";
import { Badge } from "@shadcn-daisy/ui";
import type { RepositoryRecord } from "@/entities/repository";
import { getRepositoryCommitActivity } from "@/entities/repository/api";
import { commitActivityRange } from "@/entities/repository/commit-activity";
import { CommitActivityHeatmap } from "@/widgets/commit-activity/CommitActivityHeatmap";

/** Repositories found so far in a running scan, in discovery order. */
export function ScanDiscoveryList({ repositories }: { repositories: RepositoryRecord[] }) {
  return (
    <section aria-label="Discovered repositories" className="grid gap-3">
      <h2 className="text-sm font-semibold">
        Discovered repositories <span className="text-muted-foreground">({repositories.length})</span>
      </h2>
      {repositories.length === 0 ? (
        <div className="rounded-lg border bg-card p-4 text-sm text-muted-foreground">Looking for repositories…</div>
      ) : (
        <ol className="grid gap-3">
          {repositories.map((repository) => (
            <DiscoveredRepository key={repository.id} repository={repository} />
          ))}
        </ol>
      )}
    </section>
  );
}

function DiscoveredRepository({ repository }: { repository: RepositoryRecord }) {
  const { start, end } = commitActivityRange();
  // Same key as the detail view, so the cache carries over once the scan completes.
  const activityQuery = useQuery({
    queryKey: ["repository-commit-activity", repository.id, start, end],
    queryFn: () => getRepositoryCommitActivity(repository.id, start, end),
  });

  return (
    <li className="grid min-w-0 gap-3 rounded-lg border bg-card p-4">
      <div className="flex min-w-0 items-center gap-3">
        {repository.isWorktree ? (
          <GitBranch aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
        ) : (
          <FolderGit2 aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
        )}
        <div className="min-w-0 flex-1">
          <div className="truncate text-sm font-medium">{repository.name}</div>
          <div className="truncate font-mono text-[11px] text-muted-foreground">{repository.relativePath}</div>
        </div>
        {repository.isWorktree ? <Badge variant="secondary">worktree</Badge> : null}
      </div>
      <CommitActivityHeatmap
        start={start}
        end={end}
        counts={activityQuery.data}
        loading={activityQuery.isPending}
        error={activityQuery.isError}
        onRetry={() => void activityQuery.refetch()}
      />
    </li>
  );
}
