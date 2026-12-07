import { isThemeName, type ThemeName } from "@shadcn-daisy/ui/theme";
import { create } from "zustand";

export type ThemePreference = "system" | ThemeName;

const storageKey = "repo-explorer.theme";

function readTheme(): ThemePreference {
  try {
    const theme = localStorage.getItem(storageKey);
    if (isThemeName(theme)) return theme;
  } catch {
    // The webview may restrict storage.
  }
  return "system";
}

export const useThemePreference = create<{
  theme: ThemePreference;
  chooseTheme: (theme: ThemePreference) => void;
}>((set) => ({
  theme: readTheme(),
  chooseTheme: (theme) => {
    set({ theme });
    try {
      localStorage.setItem(storageKey, theme);
    } catch {
      // The selection still applies for this session.
    }
  },
}));
