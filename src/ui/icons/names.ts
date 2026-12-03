export const ICON_NAMES = [
  "folder", "folder-open", "request-http", "request-graphql", "request-grpc", "request-soap",
  "request-ws", "webhook", "environment", "git", "mock", "journey", "play", "stop", "plus",
  "close", "settings", "sun", "moon", "chevron-left", "chevron-right", "chevron-down",
  "search", "history", "send", "sidebar", "more", "download", "note", "window-minimize",
  "window-maximize",
] as const;

export type IconName = (typeof ICON_NAMES)[number];
