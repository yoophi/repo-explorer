import type { Preview } from "@storybook/react-vite";

import { StorybookProviders } from "./app";
import { startDocumentTheme } from "../src/app/theme";
import "../src/app/styles/index.css";

const stopDocumentTheme = startDocumentTheme();
import.meta.hot?.dispose(stopDocumentTheme);

const preview: Preview = {
  decorators: [
    (Story) => (
      <StorybookProviders>
        <div className="min-h-screen bg-background text-foreground">
          <Story />
        </div>
      </StorybookProviders>
    ),
  ],
  parameters: {
    controls: {
      matchers: {
        color: /(background|color)$/i,
        date: /Date$/i,
      },
    },
    docs: {
      toc: true,
    },
    layout: "fullscreen",
  },
};

export default preview;
