import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@shadcn-daisy/ui";
import { isThemeName, themeNames } from "@shadcn-daisy/ui/theme";
import { Palette } from "lucide-react";
import type { ThemePreference } from "../model/theme";

export function ThemeSelector({ theme, onChange }: {
  theme: ThemePreference;
  onChange: (theme: ThemePreference) => void;
}) {
  return (
    <Select value={theme} onValueChange={(value) => {
      if (value === "system" || isThemeName(value)) onChange(value);
    }}>
      <SelectTrigger size="sm" aria-label="Theme" className="w-34 shrink-0 gap-2">
        <Palette aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
        <span className="min-w-0 flex-1 truncate text-left"><SelectValue /></span>
      </SelectTrigger>
      <SelectContent align="end">
        <SelectItem value="system">System</SelectItem>
        {themeNames.map((name) => <SelectItem key={name} value={name}>{name}</SelectItem>)}
      </SelectContent>
    </Select>
  );
}
