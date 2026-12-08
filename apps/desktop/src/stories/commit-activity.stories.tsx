import type { Meta, StoryObj } from "@storybook/react-vite";
import { commitActivityRange } from "@/entities/repository/commit-activity";
import { CommitActivityHeatmap } from "@/widgets/commit-activity/CommitActivityHeatmap";

const meta = {
  title: "Organisms/Commit Activity Heatmap",
  component: CommitActivityHeatmap,
  args: {
    ...commitActivityRange(new Date(2026, 11, 4)),
    counts: {
      "2025-12-20": 1,
      "2026-01-10": 5,
      "2026-06-17": 3,
      "2026-11-29": 8,
      "2026-12-01": 15,
      "2026-12-04": 2,
    },
  },
} satisfies Meta<typeof CommitActivityHeatmap>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Activity: Story = {};
export const Empty: Story = { args: { counts: {} } };
export const Loading: Story = { args: { counts: undefined, loading: true } };
export const Error: Story = { args: { counts: undefined, error: true, onRetry: () => {} } };
