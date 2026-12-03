export const ICON_NAMES = [
  "folder", "folder-open", "webhook", "environment", "git", "mock", "journey", "play", "stop", "plus",
  "close", "settings", "sun", "moon", "chevron-left", "chevron-right", "chevron-down",
  "search", "history", "send", "sidebar", "more", "download", "note", "window-minimize",
  "window-maximize",
  "copy", "clock", "check", "lock", "database", "loader", "globe", "filter", "grpc", "fit",
] as const;

export type IconName = (typeof ICON_NAMES)[number];
