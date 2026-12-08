import { SettingsSection } from "@yoophi/settings-ui";
import { ThemeSelector, useThemePreference } from "@/features/choose-theme";

export function SettingsPage() {
  const theme = useThemePreference((state) => state.theme);
  const chooseTheme = useThemePreference((state) => state.chooseTheme);

  return (
    <main className="h-screen bg-background p-6 text-foreground">
      <SettingsSection
        title="Appearance"
        description="System follows the operating system's light or dark mode."
        actions={<ThemeSelector theme={theme} onChange={chooseTheme} />}
      >
        {null}
      </SettingsSection>
    </main>
  );
}
