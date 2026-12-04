import type { ReactNode } from "react";
import type { StatusTone } from "./statusTone";

export interface StatusPillProps {
  readonly tone: StatusTone;
  /** The state in words; colour only repeats it. */
  readonly children: ReactNode;
}

export function StatusPill({ tone, children }: StatusPillProps) {
  return (
    <span className={`status-pill status-pill-${tone}`}>
      <span className="status-pill-dot" aria-hidden="true" />
      <span>{children}</span>
    </span>
  );
}
