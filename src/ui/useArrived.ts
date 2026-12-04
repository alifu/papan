import { useState } from "react";

/** Tells which rows happened after the list appeared, so opening it highlights nothing. */
export function useArrivedSinceMount(): (atMs: number | null) => boolean {
  const [since] = useState(() => Date.now());
  return (atMs) => atMs !== null && atMs >= since;
}
