import { resolveTheme, THEME_MODES, useThemeStore, type ThemeMode } from "../theme/themeStore";
import { Menu } from "../ui/Menu";

const MODE_LABEL: Readonly<Record<ThemeMode, string>> = { system: "System", light: "Light", dark: "Dark" };

/** Title bar theme button; its icon shows the theme in use. */
export function ThemeSwitcher() {
  const mode = useThemeStore((s) => s.mode);
  const systemTheme = useThemeStore((s) => s.systemTheme);
  const setMode = useThemeStore((s) => s.setMode);

  return (
    <Menu
      label="Theme"
      icon={resolveTheme(mode, systemTheme) === "dark" ? "moon" : "sun"}
      className="menu-end"
      items={THEME_MODES.map((option) => ({
        label: MODE_LABEL[option],
        checked: mode === option,
        onSelect: () => setMode(option),
      }))}
    />
  );
}
