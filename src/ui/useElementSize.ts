import { useCallback, useRef, useState } from "react";

export interface ElementSize {
  readonly width: number;
  readonly height: number;
}

const UNMEASURED: ElementSize = { width: 0, height: 0 };

/** The size of the element given the returned ref; zero until measured. */
export function useElementSize(): readonly [ElementSize, (element: HTMLElement | null) => void] {
  const [size, setSize] = useState(UNMEASURED);
  const observer = useRef<ResizeObserver | null>(null);
  const ref = useCallback((element: HTMLElement | null) => {
    observer.current?.disconnect();
    observer.current = null;
    if (!element || typeof ResizeObserver === "undefined") return;
    observer.current = new ResizeObserver(([entry]) => {
      if (!entry) return;
      const { width, height } = entry.contentRect;
      setSize({ width: Math.round(width), height: Math.round(height) });
    });
    observer.current.observe(element);
  }, []);
  return [size, ref];
}
