import { useState, type ReactNode } from "react";
import { Splitter } from "../../ui/Splitter";
import { useElementSize, type ElementSize } from "../../ui/useElementSize";

/** Below this main-area width the panes stack. */
export const STACK_BELOW = 720;

const KEY_STEP = 16;
const STACKED_SHARE = 0.42;
const SIDE = { min: 280, restMin: 300, fallback: 480, max: 900 } as const;
const STACK = { min: 120, restMin: 120, fallback: 260, max: 600 } as const;

interface Axis {
  readonly stacked: boolean;
  readonly min: number;
  readonly max: number;
  readonly initial: number;
}

function axisFor({ width, height }: ElementSize): Axis {
  const stacked = width > 0 && width < STACK_BELOW;
  const limits = stacked ? STACK : SIDE;
  const room = stacked ? height : width;
  const max = room > 0 ? Math.max(limits.min, room - limits.restMin) : limits.max;
  const share = Math.round(room * (stacked ? STACKED_SHARE : 0.5));
  return { stacked, min: limits.min, max, initial: room > 0 ? share : limits.fallback };
}

export interface RequestSplitProps {
  readonly request: ReactNode;
  readonly response: ReactNode;
}

/** The request pane and the response pane: side by side, or stacked in a narrow main area. */
export function RequestSplit({ request, response }: RequestSplitProps) {
  const [size, ref] = useElementSize();
  const axis = axisFor(size);
  // Each direction remembers its own size; null follows the available room.
  const [chosen, setChosen] = useState<{ side: number | null; stack: number | null }>({ side: null, stack: null });
  const key = axis.stacked ? "stack" : "side";
  const clamp = (value: number) => Math.min(axis.max, Math.max(axis.min, value));
  const value = clamp(chosen[key] ?? axis.initial);
  const resize = (next: number) => setChosen((current) => ({ ...current, [key]: clamp(next) }));
  const sized = axis.stacked ? { height: value } : size.width > 0 || chosen.side !== null ? { width: value } : undefined;

  return (
    <div ref={ref} className={axis.stacked ? "request-split request-split-stacked" : "request-split"}>
      <div className="request-pane" style={sized}>{request}</div>
      <Splitter
        orientation={axis.stacked ? "horizontal" : "vertical"}
        label="Resize response"
        value={value}
        min={axis.min}
        max={axis.max}
        step={KEY_STEP}
        onResize={resize}
        onToggle={() => setChosen((current) => ({ ...current, [key]: null }))}
      />
      <div className="response-pane">{response}</div>
    </div>
  );
}
