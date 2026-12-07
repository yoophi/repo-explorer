import type { Meta, StoryObj } from "@storybook/react-vite";
import { useArgs } from "storybook/preview-api";
import { fn } from "storybook/test";
import { ThemeSelector } from "@/features/choose-theme";

const meta = {
  title: "Molecules/ThemeSelector",
  component: ThemeSelector,
  args: { theme: "system", onChange: fn() },
  render: function Render(args) {
    const [{ theme }, updateArgs] = useArgs<typeof args>();
    return (
      <div data-theme={theme === "system" ? undefined : theme} className="m-6 w-fit rounded-lg border bg-background p-4 text-foreground">
        <ThemeSelector theme={theme} onChange={(next) => {
          args.onChange(next);
          updateArgs({ theme: next });
        }} />
      </div>
    );
  },
} satisfies Meta<typeof ThemeSelector>;

export default meta;

type Story = StoryObj<typeof meta>;

export const System: Story = {};
export const Light: Story = { args: { theme: "caramellatte" } };
export const Dark: Story = { args: { theme: "night" } };
