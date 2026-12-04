import { useEffect } from "react";
import { useLayoutStore } from "./layoutStore";

/** Below this window width the sidebar starts collapsed. */
export const NARROW_QUERY = "(max-width: 1099.98px)";

export function useNarrowWindow(): void {
  const setNarrow = useLayoutStore((s) => s.setNarrow);
  useEffect(() => {
    const query = window.matchMedia?.(NARROW_QUERY);
    if (!query) return;
    setNarrow(query.matches);
    const onChange = (event: { matches: boolean }) => setNarrow(event.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, [setNarrow]);
}
