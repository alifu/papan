/** Where reading a list stands. "Nothing here" may only be said once it is `ready`. */
export type LoadState = "loading" | "failed" | "ready";

/** The state of data that is cached per key and absent until its first read. */
export const keyedState = (data: unknown, failed: boolean | undefined): LoadState =>
  failed ? "failed" : data === undefined ? "loading" : "ready";

/** One state for several reads shown together: a failure wins, then anything still loading. */
export const combinedState = (states: readonly LoadState[]): LoadState =>
  states.includes("failed") ? "failed" : states.includes("loading") ? "loading" : "ready";
