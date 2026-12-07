import { useThemePreference } from "@/features/choose-theme";

function applyTheme({ theme }: ReturnType<typeof useThemePreference.getState>) {
  // With no explicit theme, the shared stylesheet follows the OS color scheme.
  if (theme === "system") {
    delete document.documentElement.dataset.theme;
  } else {
    document.documentElement.dataset.theme = theme;
  }
}

export function startDocumentTheme() {
  applyTheme(useThemePreference.getState());
  return useThemePreference.subscribe(applyTheme);
}
