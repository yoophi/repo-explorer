import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { Group, Panel, Separator } from "react-resizable-panels";
import {
  BookOpen,
  Check,
  ChevronRight,
  Copy,
  FileJson,
  FolderOpen,
  FolderGit2,
  GitBranch,
  LayoutList,
  Link2,
  MoreHorizontal,
  Pin,
  RefreshCw,
  Search,
  SquareTerminal,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useSettings } from "@yoophi/settings-core/react";
import { createSettingsDraft, editSettingsDraft, syncSettingsDraft, planSettingsDraft, confirmSettingsDraft } from "@yoophi/settings-core";
import { ScanStatusPanel } from "@yoophi/ui-base/components/scan-status-panel";
import { SettingsField, SettingsSection, SettingsStatus } from "@yoophi/settings-ui";
import { Badge, Button, Input } from "@shadcn-daisy/ui";
import {
  defaultRepoPreferences,
  parseMaxDepthDraft,
  repoPreferencesStore,
} from "@/entities/preferences";
import {
  getAppInfo,
  cancelRepositoryScan,
  ScanSession,
  installScanSubscriptions,
  displayedRepositories,
  discardPreview,
  listRepositories,
  openRepositoryInFinder,
  openRepositoryInTerminal,
  scanRepositories,
  selectVisibleRepository,
  updateRepositoryMetadata,
  type RepositoryRecord,
  type RepositoryScanProgress,
  type RepositoryScanItem,
  type RepositoryScanTerminal,
  type ScanViewStatus,
  type TerminalApp,
} from "@/entities/repository";
import { getRepositoryCommitActivity } from "@/entities/repository/api";
import { commitActivityRange } from "@/entities/repository/commit-activity";
import { CommitActivityHeatmap } from "@/widgets/commit-activity/CommitActivityHeatmap";
import { ScanDiscoveryList } from "@/widgets/scan-discovery/ScanDiscoveryList";

type RepositoryTreeNode = {
  repository: RepositoryRecord;
  children: RepositoryTreeNode[];
};

const terminalOptions: { app: TerminalApp; label: string }[] = [
  { app: "terminal", label: "Terminal" },
  { app: "iterm2", label: "iTerm2" },
  { app: "ghostty", label: "Ghostty" },
  { app: "wezterm", label: "WezTerm" },
];


export function RepositoryPage() {
  const queryClient = useQueryClient();
  const preferences = useSettings(repoPreferencesStore);
  const { rootPath, maxDepth } = preferences.value;
  const [depthDraft, setDepthDraft] = useState(() => createSettingsDraft(maxDepth, String));
  const depthDraftRef = useRef(depthDraft);
  const maxDepthDraft = depthDraft.text;
  const [depthError, setDepthError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedRepositoryId, setSelectedRepositoryId] = useState<string | null>(null);
  const [showList, setShowList] = useState(false);
  const [expandedRepositoryIds, setExpandedRepositoryIds] = useState<Set<string>>(() => new Set());
  const [description, setDescription] = useState("");
  const [tagsText, setTagsText] = useState("");
  const [pinned, setPinned] = useState(false);
  const [scanProgress, setScanProgress] = useState<RepositoryScanProgress | null>(null);
  const [scanTerminal, setScanTerminal] = useState<RepositoryScanTerminal | null>(null);
  const [scanStatus, setScanStatus] = useState<ScanViewStatus>("idle");
  const [scanError, setScanError] = useState<string | null>(null);
  const [previewRepositories, setPreviewRepositories] = useState<RepositoryRecord[]>([]);
  const previewItemsRef = useRef(new Map<string, RepositoryRecord>());
  const previewTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [listenerReady, setListenerReady] = useState(false);
  const scanSessionRef = useRef<ScanSession | null>(null);
  const [repositoryActionError, setRepositoryActionError] = useState<string | null>(null);
  const [repositoryActionPending, setRepositoryActionPending] = useState<string | null>(null);
  const [repositoryCopyMessage, setRepositoryCopyMessage] = useState<string | null>(null);
  const [repositoryCopyError, setRepositoryCopyError] = useState<string | null>(null);

  const appInfoQuery = useQuery({
    queryKey: ["app-info"],
    queryFn: getAppInfo,
  });
  const repositoriesQuery = useQuery({
    queryKey: ["repositories"],
    queryFn: listRepositories,
  });
  const repositories = displayedRepositories(repositoriesQuery.data ?? [], previewRepositories, scanStatus);
  const selectedRepository = useMemo(
    () => repositories.find((repository) => repository.id === selectedRepositoryId) ?? null,
    [repositories, selectedRepositoryId],
  );
  const savedDescription = selectedRepository?.metadata.description ?? "";
  const savedTagsText = selectedRepository?.metadata.tags.join(", ") ?? "";
  const savedPinned = selectedRepository?.metadata.pinned ?? false;
  const tree = useMemo(() => buildRepositoryTree(repositories, searchQuery), [repositories, searchQuery]);
  const visibleRepositoryIds = useMemo(() => collectTreeIds(tree), [tree]);
  const updateMetadataMutation = useMutation({
    mutationFn: () =>
      updateRepositoryMetadata({
        repositoryId: selectedRepository?.id ?? "",
        description,
        tags: tagsText.split(","),
        pinned,
      }),
    onSuccess: (updatedRepository) => {
      queryClient.setQueryData<RepositoryRecord[]>(["repositories"], (currentRepositories = []) =>
        currentRepositories.map((repository) =>
          repository.id === updatedRepository.id ? updatedRepository : repository,
        ),
      );
      void queryClient.invalidateQueries({ queryKey: ["repositories"] });
    },
  });

  useEffect(() => {
    updateDepthDraft(syncSettingsDraft(depthDraftRef.current, maxDepth, String));
  }, [maxDepth]);

  function updateDepthDraft(next: typeof depthDraft) {
    depthDraftRef.current = next;
    setDepthDraft(next);
  }

  function commitMaxDepth(): number | null {
    const confirmed = repoPreferencesStore.getSnapshot().value.maxDepth;
    const current = syncSettingsDraft(depthDraftRef.current, confirmed, String);
    const { value, needsWrite } = planSettingsDraft(current, parseMaxDepthDraft);
    if (value === null) {
      setDepthError("Max depth must be an integer from 0 to 20.");
      return null;
    }
    setDepthError(null);
    if (needsWrite && !repoPreferencesStore.update((current) => ({ ...current, maxDepth: value }))) {
      return null;
    }
    updateDepthDraft(confirmSettingsDraft(current, value, String));
    return value;
  }

  function resetPreferences() {
    if (!repoPreferencesStore.reset()) return;
    updateDepthDraft(createSettingsDraft(defaultRepoPreferences.maxDepth, String));
    setDepthError(null);
  }

  useEffect(() => {
    let active = true;
    let unsubscribeAll = () => {};
    const clearPreview = () => {
      if (previewTimerRef.current !== null) clearTimeout(previewTimerRef.current);
      previewTimerRef.current = null;
      setPreviewRepositories(discardPreview(previewItemsRef.current));
    };
    setListenerReady(false);
    setScanStatus("idle");
    setScanError(null);
    setScanProgress(null);
    setScanTerminal(null);
    clearPreview();
    const session = new ScanSession(
      { start: scanRepositories, cancel: cancelRepositoryScan },
      {
        onProgress: setScanProgress,
        onItem: ({ repository }) => {
          previewItemsRef.current.set(repository.id, repository);
          if (previewTimerRef.current === null) {
            previewTimerRef.current = setTimeout(() => {
              previewTimerRef.current = null;
              if (active) setPreviewRepositories([...previewItemsRef.current.values()]);
            }, 50);
          }
        },
        onTerminal: (terminal) => {
          clearPreview();
          setScanStatus("idle");
          setScanTerminal(terminal);
          if (terminal.status === "completed" && terminal.repositories) {
            queryClient.setQueryData(["repositories"], terminal.repositories);
            setExpandedRepositoryIds(new Set(terminal.repositories.map((repository) => repository.id)));
            setSelectedRepositoryId((currentId) => currentId ?? terminal.repositories?.[0]?.id ?? null);
          } else {
            if (terminal.status === "failed") setScanError(terminal.error ?? "Repository scan failed");
            void queryClient.invalidateQueries({ queryKey: ["repositories"] });
          }
        },
        onStartError: (error) => {
          clearPreview();
          setScanStatus("idle");
          setScanError(String(error));
          void queryClient.invalidateQueries({ queryKey: ["repositories"] });
        },
        onCancelError: (error) => {
          setScanStatus("running");
          setScanError(`Could not cancel scan: ${String(error)}`);
        },
      },
    );
    const subscriptions = installScanSubscriptions([
      listen<RepositoryScanProgress>("repository_scan_progress", (event) => session.progress(event.payload)),
      listen<RepositoryScanItem>("repository_scan_item", (event) => session.item(event.payload)),
      listen<RepositoryScanTerminal>("repository_scan_terminal", (event) => session.terminal(event.payload)),
    ], () => active);
    void subscriptions.then((release) => {
      unsubscribeAll = release;
      if (active) {
        scanSessionRef.current = session;
        setListenerReady(true);
      }
    }).catch((error: unknown) => {
      if (!active) return;
      active = false;
      session.dispose();
      scanSessionRef.current = null;
      unsubscribeAll();
      clearPreview();
      setScanError(`Could not subscribe to scan events: ${String(error)}`);
    });

    return () => {
      active = false;
      session.dispose();
      if (scanSessionRef.current === session) scanSessionRef.current = null;
      unsubscribeAll();
      if (previewTimerRef.current !== null) clearTimeout(previewTimerRef.current);
      previewTimerRef.current = null;
      discardPreview(previewItemsRef.current);
    };
  }, [queryClient]);

  function startScan() {
    const session = scanSessionRef.current;
    if (!session || !listenerReady) return;
    const depth = commitMaxDepth();
    if (depth === null) return;
    const scanId = crypto.randomUUID();
    if (!session.start({ scanId, rootPath: repoPreferencesStore.getSnapshot().value.rootPath, maxDepth: depth })) return;
    setScanStatus("running");
    setScanError(null);
    setScanTerminal(null);
    if (previewTimerRef.current !== null) clearTimeout(previewTimerRef.current);
    previewTimerRef.current = null;
    setPreviewRepositories(discardPreview(previewItemsRef.current));
    setSelectedRepositoryId(null);
    setScanProgress({
      scanId,
      phase: "started",
      currentPath: rootPath,
      visitedDirectories: 0,
      discoveredRepositories: 0,
      message: "Starting repository scan",
    });
  }

  function cancelScan() {
    if (scanSessionRef.current?.cancel()) {
      if (previewTimerRef.current !== null) clearTimeout(previewTimerRef.current);
      previewTimerRef.current = null;
      setPreviewRepositories(discardPreview(previewItemsRef.current));
      setScanStatus("cancelling");
    }
  }

  useEffect(() => {
    setRepositoryActionError(null);
    setRepositoryActionPending(null);
    setRepositoryCopyMessage(null);
    setRepositoryCopyError(null);
  }, [selectedRepositoryId]);

  useEffect(() => {
    // No selection while scanning; the completed scan picks the first sorted repository.
    if (scanStatus === "running") return;
    const orderedVisibleIds = [...visibleRepositoryIds];
    setSelectedRepositoryId((current) => selectVisibleRepository(current, repositories, orderedVisibleIds));
  }, [repositories, visibleRepositoryIds, scanStatus]);

  useEffect(() => {
    setDescription(savedDescription);
    setTagsText(savedTagsText);
    setPinned(savedPinned);
  }, [selectedRepositoryId, savedDescription, savedTagsText, savedPinned]);

  useEffect(() => {
    if (searchQuery.trim()) {
      setExpandedRepositoryIds(new Set(repositories.map((repository) => repository.id)));
    }
  }, [repositories, searchQuery]);

  async function selectRootDirectory() {
    const selectedPath = await open({
      directory: true,
      multiple: false,
      title: "Select repository root",
    });

    if (typeof selectedPath === "string") {
      repoPreferencesStore.update((current) => ({ ...current, rootPath: selectedPath }));
    }
  }

  async function handleOpenRepositoryInFinder(repository: RepositoryRecord) {
    setRepositoryActionPending("finder");
    setRepositoryActionError(null);

    try {
      await openRepositoryInFinder(repository);
    } catch (error) {
      setRepositoryActionError(error instanceof Error ? error.message : String(error));
    } finally {
      setRepositoryActionPending(null);
    }
  }

  async function handleOpenRepositoryInTerminal(repository: RepositoryRecord, terminalApp: TerminalApp) {
    setRepositoryActionPending(terminalApp);
    setRepositoryActionError(null);

    try {
      await openRepositoryInTerminal({
        repositoryId: repository.id,
        terminalApp,
      });
    } catch (error) {
      setRepositoryActionError(error instanceof Error ? error.message : String(error));
    } finally {
      setRepositoryActionPending(null);
    }
  }

  async function handleCopyRepositoryPath(repository: RepositoryRecord) {
    setRepositoryCopyMessage(null);
    setRepositoryCopyError(null);

    try {
      await copyTextToClipboard(repository.path);
      setRepositoryCopyMessage("디렉토리 경로를 클립보드에 복사했습니다.");
      window.setTimeout(() => {
        setRepositoryCopyMessage(null);
      }, 2000);
    } catch (error) {
      setRepositoryCopyError(
        error instanceof Error ? error.message : "디렉토리 경로를 복사하지 못했습니다.",
      );
    }
  }

  function showRepository(repositoryId: string) {
    setShowList(false);
    setSelectedRepositoryId(repositoryId);
  }

  function toggleExpanded(repositoryId: string) {
    setExpandedRepositoryIds((currentIds) => {
      const nextIds = new Set(currentIds);
      if (nextIds.has(repositoryId)) {
        nextIds.delete(repositoryId);
      } else {
        nextIds.add(repositoryId);
      }

      return nextIds;
    });
  }

  const listError =
    repositoriesQuery.error instanceof Error ? repositoriesQuery.error.message : null;
  const updateError =
    updateMetadataMutation.error instanceof Error ? updateMetadataMutation.error.message : null;

  return (
    <main className="h-screen bg-background text-foreground">
      <Group className="h-full" id="repository-workspace-layout" orientation="horizontal">
        <Panel className="min-w-0" defaultSize="420px" groupResizeBehavior="preserve-pixel-size" id="repository-navigation" maxSize="640px" minSize="280px">
      <aside className="flex h-full min-h-0 flex-col bg-sidebar">
        <div className="border-b p-4">
          <div className="flex items-center gap-2.5 text-base font-semibold tracking-tight">
            <span className="grid size-8 place-items-center rounded-md bg-primary text-primary-foreground">
              <FolderGit2 aria-hidden="true" className="size-4" />
            </span>
            Repo Explorer
          </div>

          <SettingsSection
            title="Scan settings"
            className="mt-5 rounded-lg border bg-card p-3"
            actions={<Button variant="ghost" size="xs" onClick={resetPreferences}>Reset settings</Button>}
          >
            <SettingsField label="Directory">
              {(field) => (
                <div className="flex gap-2">
                  <Input
                    {...field}
                    className="h-8 flex-1 px-2 text-sm"
                    value={rootPath}
                    onChange={(event) => {
                      repoPreferencesStore.update((current) => ({ ...current, rootPath: event.target.value }));
                    }}
                  />
                  <Button variant="outline" size="icon-sm" aria-label="Choose directory" onClick={() => void selectRootDirectory()}>
                    <FolderGit2 className="size-4" />
                  </Button>
                </div>
              )}
            </SettingsField>

            <div className="flex items-end gap-2">
              <div className="flex-1">
                <SettingsField label="Max depth">
                  {(field) => (
                    <Input
                      {...field}
                      className="h-8 px-2 text-sm"
                      min={0}
                      max={20}
                      step={1}
                      type="number"
                      value={maxDepthDraft}
                      onChange={(event) => {
                        updateDepthDraft(editSettingsDraft(depthDraftRef.current, event.target.value, String));
                        setDepthError(null);
                      }}
                      onBlur={() => {
                        if (depthDraftRef.current.dirty) commitMaxDepth();
                        else updateDepthDraft(syncSettingsDraft(depthDraftRef.current, repoPreferencesStore.getSnapshot().value.maxDepth, String));
                      }}
                    />
                  )}
                </SettingsField>
              </div>
              <Button size="sm" disabled={!rootPath || parseMaxDepthDraft(maxDepthDraft) === null || !listenerReady || scanStatus !== "idle"} onClick={startScan}>
                <Search className="size-4" />
                Scan
              </Button>
            </div>
            <SettingsStatus error={preferences.error ?? depthError} />
          </SettingsSection>

          <div className="mt-4 grid gap-3">
            <label className="grid gap-1 text-xs font-medium text-muted-foreground" htmlFor="repo-search">
              Search
              <span className="relative">
                <Search aria-hidden="true" className="pointer-events-none absolute left-2.5 top-1/2 size-4 -translate-y-1/2" />
                <Input
                  id="repo-search"
                  className="h-8 pl-8 text-sm font-normal"
                  placeholder="name, path, tag, origin, README"
                  value={searchQuery}
                  onChange={(event) => setSearchQuery(event.target.value)}
                />
              </span>
            </label>

            {scanError ? <div className="text-xs text-destructive">{scanError}</div> : null}
            {scanProgress ? (
              <ScanProgressPanel
                progress={scanProgress}
                status={scanStatus}
                terminal={scanTerminal}
                onCancel={cancelScan}
                onRetry={startScan}
                retryDisabled={!rootPath || parseMaxDepthDraft(maxDepthDraft) === null || !listenerReady}
              />
            ) : null}
          </div>
        </div>

        <div className="flex items-center justify-between border-b px-4 py-2">
          <span className="text-xs font-medium text-muted-foreground">
            {visibleRepositoryIds.size} shown / {repositories.length} repos{scanStatus === "running" ? " · Preview" : ""}
          </span>
          <div className="flex items-center gap-1">
            <Button
              variant={showList ? "secondary" : "ghost"}
              size="icon-sm"
              aria-label="Show repository list"
              aria-pressed={showList}
              disabled={scanStatus === "running"}
              onClick={() => setShowList((current) => !current)}
            >
              <LayoutList className="size-4" />
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Refresh repositories"
              onClick={() => void repositoriesQuery.refetch()}
              disabled={repositoriesQuery.isFetching}
            >
              <RefreshCw className="size-4" />
            </Button>
          </div>
        </div>

        {listError ? <div className="p-4 text-xs text-destructive">{listError}</div> : null}

        <div className="min-h-0 flex-1 overflow-auto">
          {scanStatus === "running" ? (
            <div className="p-4 text-sm text-muted-foreground">The repository tree appears when the scan completes.</div>
          ) : tree.length > 0 ? (
            tree.map((node) =>
              renderRepositoryTreeNode({
                node,
                depth: 0,
                expandedRepositoryIds,
                selectedRepositoryId,
                onSelect: showRepository,
                onToggle: toggleExpanded,
              }),
            )
          ) : (
            <div className="p-4 text-sm text-muted-foreground">No repositories found.</div>
          )}
        </div>
      </aside>
      </Panel>
      <Separator className="w-1 cursor-col-resize bg-border transition-colors hover:bg-ring" id="repository-layout-resizer" />
      <Panel className="min-w-0" id="repository-detail" minSize="360px">
      <section className="flex h-full min-h-0 min-w-0 flex-col">
        <header className="flex min-h-15 shrink-0 items-center justify-between gap-3 border-b bg-card px-4">
          <div className="min-w-0">
            <h1 className="truncate text-sm font-semibold">Repository Workspace</h1>
            <p className="truncate text-xs text-muted-foreground">
              {appInfoQuery.data
                ? `${appInfoQuery.data.name} ${appInfoQuery.data.version}`
                : "Local repository catalog"}
            </p>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <Button
              aria-label="Refresh repository details"
              variant="outline"
              size="icon-sm"
              onClick={() => {
                void appInfoQuery.refetch();
                void repositoriesQuery.refetch();
                void queryClient.invalidateQueries({ queryKey: ["repository-commit-activity"] });
              }}
            >
              <RefreshCw className="size-4" />
            </Button>
          </div>
        </header>

        <div className="min-h-0 flex-1 overflow-auto bg-muted/35 p-6">
          {scanStatus === "running" ? (
            <ScanDiscoveryList scanning repositories={previewRepositories} />
          ) : showList ? (
            <ScanDiscoveryList
              repositories={repositories.filter((repository) => visibleRepositoryIds.has(repository.id))}
              onSelect={showRepository}
            />
          ) : selectedRepository ? (
            <RepositoryDetail
              actionError={repositoryActionError}
              actionPending={repositoryActionPending}
              copyError={repositoryCopyError}
              copyMessage={repositoryCopyMessage}
              onCopyPath={handleCopyRepositoryPath}
              onOpenFinder={handleOpenRepositoryInFinder}
              onOpenTerminal={handleOpenRepositoryInTerminal}
              description={description}
              pinned={pinned}
              repository={selectedRepository}
              tagsText={tagsText}
              updateError={updateError}
              updatePending={updateMetadataMutation.isPending}
              onDescriptionChange={setDescription}
              onPinnedChange={setPinned}
              onSave={() => updateMetadataMutation.mutate()}
              onTagsTextChange={setTagsText}
            />
          ) : (
            <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
              Scan a directory to build the repository tree.
            </div>
          )}
        </div>
      </section>
      </Panel>
      </Group>
    </main>
  );
}

function ScanProgressPanel({
  progress,
  status,
  terminal,
  onCancel,
  onRetry,
  retryDisabled,
}: {
  progress: RepositoryScanProgress;
  status: "idle" | "running" | "cancelling";
  terminal: RepositoryScanTerminal | null;
  onCancel: () => void;
  onRetry: () => void;
  retryDisabled: boolean;
}) {
  return (
    <ScanStatusPanel
      className="text-xs"
      phase={terminal?.status === "completed" ? "Scan complete" : status === "cancelling" ? "Cancelling scan" : status === "idle" ? "Scan stopped" : "Scanning repositories"}
      status={terminal?.status ?? progress.phase}
      counts={[{ key: "visited", label: "Visited", value: progress.visitedDirectories }, { key: "found", label: "Found", value: progress.discoveredRepositories }]}
      path={progress.currentPath}
      message={progress.message}
      onCancel={status === "idle" ? undefined : onCancel}
      cancelDisabled={status === "cancelling"}
      cancelLabel="Cancel"
      onRetry={status === "idle" ? onRetry : undefined}
      retryDisabled={retryDisabled}
      retryLabel="Scan again"
    />
  );
}

function RepositoryDetail({
  actionError,
  actionPending,
  copyError,
  copyMessage,
  description,
  pinned,
  repository,
  tagsText,
  updateError,
  updatePending,
  onDescriptionChange,
  onCopyPath,
  onOpenFinder,
  onOpenTerminal,
  onPinnedChange,
  onSave,
  onTagsTextChange,
}: {
  actionError: string | null;
  actionPending: string | null;
  copyError: string | null;
  copyMessage: string | null;
  description: string;
  pinned: boolean;
  repository: RepositoryRecord;
  tagsText: string;
  updateError: string | null;
  updatePending: boolean;
  onDescriptionChange: (description: string) => void;
  onCopyPath: (repository: RepositoryRecord) => Promise<void>;
  onOpenFinder: (repository: RepositoryRecord) => Promise<void>;
  onOpenTerminal: (repository: RepositoryRecord, terminalApp: TerminalApp) => Promise<void>;
  onPinnedChange: (pinned: boolean) => void;
  onSave: () => void;
  onTagsTextChange: (tagsText: string) => void;
}) {
  const [actionsOpen, setActionsOpen] = useState(false);
  const { start, end } = commitActivityRange();
  const activityQuery = useQuery({
    queryKey: ["repository-commit-activity", repository.id, start, end],
    queryFn: () => getRepositoryCommitActivity(repository.id, start, end),
  });
  const gitHead = repository.gitHead;
  const branchLabel = gitHead?.kind === "branch"
    ? gitHead.name
    : gitHead?.kind === "detached"
      ? `Detached HEAD (${gitHead.commit})`
      : "Unavailable";

  async function runRepositoryAction(action: () => Promise<void>) {
    setActionsOpen(false);
    await action();
  }

  return (
    <div className="mx-auto grid max-w-5xl gap-4">
      <div className="rounded-lg border bg-card p-4">
        <div className="flex min-w-0 items-start justify-between gap-3">
          <div className="min-w-0">
            <div className="flex min-w-0 items-center gap-2">
              <h2 className="truncate text-xl font-semibold tracking-tight">{repository.name}</h2>
              {repository.metadata.pinned ? <Pin className="size-4 shrink-0" /> : null}
              {repository.isWorktree ? (
                <Badge variant="secondary">worktree</Badge>
              ) : null}
            </div>
          </div>

          <div className="relative shrink-0">
            <Button
              aria-label="Repository actions"
              aria-expanded={actionsOpen}
              aria-haspopup="menu"
              variant="outline"
              size="icon-sm"
              onClick={() => setActionsOpen((current) => !current)}
            >
              <MoreHorizontal className="size-4" />
            </Button>

            {actionsOpen ? (
              <div
                className="absolute right-0 top-9 z-10 w-52 overflow-hidden rounded-lg border bg-popover p-1 text-sm text-popover-foreground shadow-lg"
                role="menu"
              >
                <button
                  className="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-muted disabled:opacity-50"
                  disabled={actionPending !== null}
                  role="menuitem"
                  type="button"
                  onClick={() => void runRepositoryAction(() => onOpenFinder(repository))}
                >
                  <FolderOpen className="size-4" />
                  Finder로 열기
                </button>

                <div className="my-1 border-t" />
                <div className="px-2 py-1 text-xs font-medium text-muted-foreground">터미널로 열기</div>
                {terminalOptions.map((option) => (
                  <button
                    className="flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left hover:bg-muted disabled:opacity-50"
                    disabled={actionPending !== null}
                    key={option.app}
                    role="menuitem"
                    type="button"
                    onClick={() =>
                      void runRepositoryAction(() => onOpenTerminal(repository, option.app))
                    }
                  >
                    <SquareTerminal className="size-4" />
                    {option.label}
                  </button>
                ))}
              </div>
            ) : null}
          </div>
        </div>
        <div className="mt-2 flex min-w-0 flex-wrap items-center gap-2">
          <div className="min-w-0 flex-1 break-all font-mono text-xs text-muted-foreground">{repository.path}</div>
          <Button
            variant="outline"
            size="sm"
            onClick={() => void onCopyPath(repository)}
            aria-label="디렉토리 절대 경로 복사"
          >
            <Copy className="size-4" />
            경로 복사
          </Button>
        </div>
        {copyMessage ? <div className="mt-2 text-xs text-foreground">{copyMessage}</div> : null}
        {copyError ? <div className="mt-2 text-xs text-destructive">{copyError}</div> : null}
        <div className="mt-2 flex items-start gap-2 text-sm">
          <GitBranch aria-hidden="true" className="mt-0.5 size-4 shrink-0" />
          <span className="shrink-0 text-muted-foreground">Branch</span>
          <span className="min-w-0 break-all">{branchLabel}</span>
        </div>
        {repository.originUrl ? (
          <div className="mt-2 flex items-center gap-2 break-all text-sm">
            <Link2 aria-hidden="true" className="size-4 shrink-0" />
            <span>{repository.originUrl}</span>
          </div>
        ) : (
          <div className="mt-2 text-sm text-muted-foreground">No git origin configured.</div>
        )}
        {actionError ? <div className="mt-2 text-xs text-destructive">{actionError}</div> : null}
      </div>

      <CommitActivityHeatmap
        start={start}
        end={end}
        counts={activityQuery.data}
        loading={activityQuery.isPending}
        error={activityQuery.isError}
        onRetry={() => void activityQuery.refetch()}
      />

      <div className="grid gap-4 rounded-lg border bg-card p-4">
        <div className="flex items-center gap-2 text-sm font-semibold">
          <FileJson className="size-4" />
          Metadata
        </div>
        <div className="break-all font-mono text-xs text-muted-foreground">{repository.metadataPath}</div>

        <label className="grid gap-1 text-sm font-medium">
          Description
          <textarea
            className="min-h-24 resize-y rounded-md border bg-background p-2 text-sm font-normal outline-none focus-visible:ring-2 focus-visible:ring-ring/40"
            value={description}
            onChange={(event) => onDescriptionChange(event.target.value)}
          />
        </label>

        <label className="grid gap-1 text-sm font-medium">
          Tags
          <Input
            className="h-8 px-2 text-sm font-normal"
            placeholder="client, archived, infra"
            value={tagsText}
            onChange={(event) => onTagsTextChange(event.target.value)}
          />
        </label>

        <label className="flex items-center gap-2 text-sm">
          <input
            checked={pinned}
            className="size-4 accent-primary"
            type="checkbox"
            onChange={(event) => onPinnedChange(event.target.checked)}
          />
          Pinned
        </label>

        {updateError ? <div className="text-xs text-destructive">{updateError}</div> : null}

        <div>
          <Button disabled={updatePending} onClick={onSave}>
            <Check className="size-4" />
            Save metadata
          </Button>
        </div>
      </div>

      <div className="rounded-lg border bg-card">
        <div className="flex items-center gap-2 border-b px-4 py-3 text-sm font-semibold">
          <BookOpen className="size-4" />
          README
        </div>
        {repository.readme ? (
          <div>
            <div className="border-b px-4 py-2 text-xs text-muted-foreground">
              {repository.readme.path}
            </div>
            <pre className="max-h-[520px] overflow-auto whitespace-pre-wrap p-4 text-sm leading-6">
              {repository.readme.content}
            </pre>
          </div>
        ) : (
          <div className="p-4 text-sm text-muted-foreground">
            No README found. Use metadata to describe this repository.
          </div>
        )}
      </div>
    </div>
  );
}

function renderRepositoryTreeNode({
  node,
  depth,
  expandedRepositoryIds,
  selectedRepositoryId,
  onSelect,
  onToggle,
}: {
  node: RepositoryTreeNode;
  depth: number;
  expandedRepositoryIds: Set<string>;
  selectedRepositoryId: string | null;
  onSelect: (repositoryId: string) => void;
  onToggle: (repositoryId: string) => void;
}) {
  const { repository } = node;
  const isSelected = repository.id === selectedRepositoryId;
  const isExpanded = expandedRepositoryIds.has(repository.id);
  const hasChildren = node.children.length > 0;
  const linkedWorktreeCount = node.children.filter(
    (childNode) => childNode.repository.isWorktree && childNode.repository.parentId === repository.id,
  ).length;

  return (
    <div key={repository.id}>
      <div
        className={`flex w-full items-start gap-1 border-b border-l-2 py-2 pr-3 text-left text-sm transition-colors ${
          isSelected ? "border-l-primary bg-background" : "border-l-transparent hover:bg-background/60"
        }`}
        style={{ paddingLeft: `${12 + depth * 18}px` }}
      >
        <button
          className="mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-sm hover:bg-background"
          aria-expanded={hasChildren ? isExpanded : undefined}
          aria-label={isExpanded ? "Collapse worktrees" : "Expand worktrees"}
          disabled={!hasChildren}
          type="button"
          onClick={() => onToggle(repository.id)}
        >
          {hasChildren ? (
            <ChevronRight className={`size-4 transition-transform ${isExpanded ? "rotate-90" : ""}`} />
          ) : null}
        </button>
        <button aria-current={isSelected ? true : undefined} className="min-w-0 flex-1 text-left" type="button" onClick={() => onSelect(repository.id)}>
          <div className="flex min-w-0 flex-wrap items-center gap-1.5">
            <div className="flex min-w-0 basis-full items-center gap-2">
              {repository.metadata.pinned ? <Pin className="size-3.5 shrink-0" /> : null}
              {repository.isWorktree ? <GitBranch className="size-3.5 shrink-0" /> : null}
              <span className="truncate font-medium">{repository.name}</span>
            </div>
            {linkedWorktreeCount > 0 ? (
              <Badge variant="secondary" className="px-1.5 py-0 text-[11px]">
                worktree {linkedWorktreeCount}
              </Badge>
            ) : null}
            {repository.isWorktree ? (
              <Badge variant="outline" className="px-1.5 py-0 text-[11px] text-muted-foreground">
                link
              </Badge>
            ) : null}
            {repository.originUrl ? (
              <Badge variant="outline" className="px-1.5 py-0 text-[11px] text-muted-foreground">
                origin
              </Badge>
            ) : null}
            {repository.gitStatus.uncommittedChanges > 0 ? (
              <Badge className="bg-warning px-1.5 py-0 text-[11px] text-warning-content">
                dirty {repository.gitStatus.uncommittedChanges}
              </Badge>
            ) : null}
            {repository.gitStatus.ahead > 0 ? (
              <Badge variant="outline" className="px-1.5 py-0 text-[11px] text-muted-foreground">
                ahead {repository.gitStatus.ahead}
              </Badge>
            ) : null}
            {repository.gitStatus.behind > 0 ? (
              <Badge variant="outline" className="px-1.5 py-0 text-[11px] text-muted-foreground">
                behind {repository.gitStatus.behind}
              </Badge>
            ) : null}
          </div>
          <div className="mt-1 truncate font-mono text-[11px] text-muted-foreground">{repository.relativePath}</div>
          {repository.originUrl ? (
            <div className="mt-1 truncate font-mono text-[11px] text-muted-foreground">{repository.originUrl}</div>
          ) : null}
          {repository.metadata.tags.length > 0 ? (
            <div className="mt-2 flex flex-wrap gap-1">
              {repository.metadata.tags.map((tag) => (
                <Badge variant="secondary" className="px-1.5 py-0 text-[11px]" key={tag}>
                  {tag}
                </Badge>
              ))}
            </div>
          ) : null}
        </button>
      </div>
      {isExpanded
        ? node.children.map((childNode) =>
            renderRepositoryTreeNode({
              node: childNode,
              depth: depth + 1,
              expandedRepositoryIds,
              selectedRepositoryId,
              onSelect,
              onToggle,
            }),
          )
        : null}
    </div>
  );
}

function buildRepositoryTree(repositories: RepositoryRecord[], searchQuery: string) {
  const query = searchQuery.trim().toLowerCase();
  const nodesById = new Map<string, RepositoryTreeNode>(
    repositories.map((repository) => [repository.id, { repository, children: [] }]),
  );
  const roots: RepositoryTreeNode[] = [];

  for (const repository of repositories) {
    const node = nodesById.get(repository.id);
    if (!node) {
      continue;
    }

    const parentId = repository.parentId ?? nearestPathParentId(repository, repositories);
    const parentNode = parentId ? nodesById.get(parentId) : null;
    if (parentNode && parentNode.repository.id !== repository.id) {
      parentNode.children.push(node);
    } else {
      roots.push(node);
    }
  }

  sortTreeNodes(roots);

  if (!query) {
    return roots;
  }

  return filterTreeNodes(roots, query);
}

function nearestPathParentId(repository: RepositoryRecord, repositories: RepositoryRecord[]) {
  return repositories
    .filter((candidate) => repository.id !== candidate.id && repository.path.startsWith(`${candidate.path}/`))
    .sort((left, right) => right.path.length - left.path.length)[0]?.id;
}

function filterTreeNodes(nodes: RepositoryTreeNode[], query: string): RepositoryTreeNode[] {
  return nodes.flatMap((node) => {
    const children = filterTreeNodes(node.children, query);
    if (repositoryMatches(node.repository, query) || children.length > 0) {
      return [{ ...node, children }];
    }

    return [];
  });
}

function repositoryMatches(repository: RepositoryRecord, query: string) {
  return [
    repository.name,
    repository.path,
    repository.relativePath,
    repository.originUrl ?? "",
    repository.metadata.description,
    repository.metadata.tags.join(" "),
    repository.readme?.content ?? "",
  ]
    .join(" ")
    .toLowerCase()
    .includes(query);
}

function sortTreeNodes(nodes: RepositoryTreeNode[]) {
  nodes.sort((left, right) =>
    Number(right.repository.metadata.pinned) - Number(left.repository.metadata.pinned) ||
    left.repository.name.localeCompare(right.repository.name) ||
    left.repository.path.localeCompare(right.repository.path),
  );

  for (const node of nodes) {
    sortTreeNodes(node.children);
  }
}

function collectTreeIds(nodes: RepositoryTreeNode[]) {
  const ids = new Set<string>();
  const visit = (node: RepositoryTreeNode) => {
    ids.add(node.repository.id);
    node.children.forEach(visit);
  };

  nodes.forEach(visit);
  return ids;
}

async function copyTextToClipboard(text: string) {
  if (navigator.clipboard?.writeText) {
    await navigator.clipboard.writeText(text);
    return;
  }

  const textarea = document.createElement("textarea");
  textarea.value = text;
  textarea.setAttribute("readonly", "");
  textarea.style.position = "fixed";
  textarea.style.left = "-9999px";
  document.body.appendChild(textarea);
  textarea.select();

  try {
    if (!document.execCommand("copy")) {
      throw new Error("디렉토리 경로를 복사하지 못했습니다.");
    }
  } finally {
    document.body.removeChild(textarea);
  }
}
