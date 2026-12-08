import { emit, listen } from "@tauri-apps/api/event";
import { useThemePreference, type ThemePreference } from "@/features/choose-theme";

const THEME_CHANGED_EVENT = "theme-changed";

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
  const unsubscribe = useThemePreference.subscribe((state, previous) => {
    applyTheme(state);
    // Keep every window (main, settings) on the same theme.
    if (state.theme !== previous.theme) void emit(THEME_CHANGED_EVENT, state.theme).catch(() => {});
  });
  const unlisten = listen<ThemePreference>(THEME_CHANGED_EVENT, ({ payload }) => {
    if (payload !== useThemePreference.getState().theme) useThemePreference.setState({ theme: payload });
  }).catch(() => undefined);
  return () => {
    unsubscribe();
    void unlisten.then((stop) => stop?.());
  };
}
