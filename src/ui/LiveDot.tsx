export interface LiveDotProps {
  /** Accessible name. Leave out when text next to the dot already says the state. */
  readonly label?: string;
  readonly live?: boolean;
  /** Changes with each hit, which starts the pulse again. */
  readonly beat?: string | number;
}

export function LiveDot({ label, live = true, beat }: LiveDotProps) {
  const named = label ? { role: "img", "aria-label": label } : { "aria-hidden": true };
  return <span key={beat} className={live ? "live-dot" : "live-dot live-dot-off"} {...named} />;
}
