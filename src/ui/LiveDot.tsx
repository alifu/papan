export interface LiveDotProps {
  /** Accessible name. Leave out when text next to the dot already says the state. */
  readonly label?: string;
  readonly live?: boolean;
}

export function LiveDot({ label, live = true }: LiveDotProps) {
  const named = label ? { role: "img", "aria-label": label } : { "aria-hidden": true };
  return <span className={live ? "live-dot" : "live-dot live-dot-off"} {...named} />;
}
