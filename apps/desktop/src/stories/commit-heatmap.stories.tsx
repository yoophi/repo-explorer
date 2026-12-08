import type { Meta, StoryObj } from "@storybook/react-vite";
import { CommitHeatmap } from "@/entities/repository";
import { sampleCommitActivity } from "../../.storybook/mocks/tauri-core";

const now = new Date(2026, 11, 8);

const meta = {
  title: "Molecules/CommitHeatmap",
  component: CommitHeatmap,
  args: { now, activity: [] },
  decorators: [(Story) => <div className="m-6 w-fit rounded-lg border bg-card p-4"><Story /></div>],
} satisfies Meta<typeof CommitHeatmap>;

export default meta;

type Story = StoryObj<typeof meta>;

/** No commits yet: both navigation buttons are disabled. */
export const Empty: Story = {};
/** Only a few commits within the last year. */
export const Sparse: Story = { args: { activity: sampleCommitActivity(now, 300, 0.05) } };
/** Busy repository with three years of history: step back with the previous button. */
export const MultiYear: Story = { args: { activity: sampleCommitActivity(now, 365 * 3, 0.6) } };
/** History stopped two years ago: the latest year is blank, earlier years are full. */
export const Dormant: Story = {
  args: { activity: sampleCommitActivity(now, 365 * 4, 0.5).filter((day) => day.date < "2024-12-01") },
};
