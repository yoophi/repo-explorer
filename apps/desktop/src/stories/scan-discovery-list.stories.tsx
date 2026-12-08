import type { Meta, StoryObj } from "@storybook/react-vite";
import type { RepositoryRecord } from "@/entities/repository";
import { ScanDiscoveryList } from "@/widgets/scan-discovery/ScanDiscoveryList";

function repository(path: string, overrides: Partial<RepositoryRecord> = {}): RepositoryRecord {
  const name = path.split("/").pop() ?? path;
  return {
    id: path,
    name,
    path,
    relativePath: path.replace("/Users/yoophi/project/", ""),
    parentId: null,
    isWorktree: false,
    originUrl: null,
    gitHead: { kind: "branch", name: "main" },
    gitStatus: { uncommittedChanges: 0, ahead: 0, behind: 0, hasUpstream: false },
    readme: null,
    metadata: { description: "", tags: [], pinned: false },
    metadataPath: `${path}/.repo-explorer.json`,
    lastSeenAt: 1_798_342_400,
    ...overrides,
  };
}

const meta = {
  title: "Organisms/Scan Discovery List",
  component: ScanDiscoveryList,
  args: {
    repositories: [
      // The Storybook invoke mock returns commits only for this first path.
      repository("/Users/yoophi/project/repo-explorer"),
      repository("/Users/yoophi/project/tauri-git-explorer"),
      repository("/Users/yoophi/project/tauri-git-explorer-worktree", {
        isWorktree: true,
        parentId: "/Users/yoophi/project/tauri-git-explorer",
      }),
      repository("/Users/yoophi/project/clients/acme/very-long-organization-name/a-repository-with-an-extremely-long-name-for-truncation"),
    ],
  },
} satisfies Meta<typeof ScanDiscoveryList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Scanning: Story = { args: { scanning: true } };
export const ScanningEmpty: Story = { args: { scanning: true, repositories: [] } };
export const Catalog: Story = { args: { onSelect: () => {} } };
export const CatalogEmpty: Story = { args: { repositories: [], onSelect: () => {} } };
