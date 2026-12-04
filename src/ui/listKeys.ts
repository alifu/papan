import type { KeyboardEvent } from "react";

/**
 * Key handler for a list: Up, Down, Home and End move focus between the elements matching `rows`.
 * Keys pressed on anything else in the list (a switch, a row menu) keep their own meaning.
 */
export const moveByArrows =
  (rows: string) =>
  (event: KeyboardEvent<HTMLElement>): void => {
    const all = Array.from(event.currentTarget.querySelectorAll<HTMLElement>(rows));
    const index = all.indexOf(event.target as HTMLElement);
    if (index < 0) return;
    const last = all.length - 1;
    const targets: Partial<Record<string, number>> = { ArrowDown: Math.min(index + 1, last), ArrowUp: Math.max(index - 1, 0), Home: 0, End: last };
    const next = targets[event.key];
    if (next === undefined) return;
    event.preventDefault();
    all[next]?.focus();
  };
