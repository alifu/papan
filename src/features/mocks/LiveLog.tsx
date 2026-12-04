import { ListState } from "../../ui/ListState";
import type { LoadState } from "../../ui/loadState";
import type { MockLogEntry } from "../../ipc/bindings";
import { moveByArrows } from "../../ui/listKeys";
import { LiveDot } from "../../ui/LiveDot";
import { MethodBadge } from "../../ui/MethodBadge";
import { statusTone } from "../../ui/statusTone";
import { relativeTime } from "../history/relativeTime";
import { useArrivedSinceMount } from "../../ui/useArrived";
import { useNow } from "../../ui/useNow";

export const LIVE_ROWS = 3;
/** How often the "ago" times are worked out again. */
const CLOCK_MS = 15_000;

export interface LiveLogProps {
  /** Newest last. */
  readonly entries: readonly MockLogEntry[];
  readonly running: boolean;
  readonly load?: LoadState;
  readonly onRetry?: () => void;
  readonly onOpen: (id: number) => void;
}

/** The newest hits, under the editor. */
export function LiveLog({ entries, running, onOpen, load = "ready", onRetry = () => {} }: LiveLogProps) {
  const now = useNow(CLOCK_MS);
  const arrived = useArrivedSinceMount();
  const newest = entries.slice(-LIVE_ROWS).reverse();
  return (
    <section className="mock-live" aria-label="Live log">
      <div className="mock-live-head">
        <h2>Live log</h2>
        <LiveDot live={running} beat={entries[entries.length - 1]?.id} />
        <span>{entries.length === 1 ? "1 request" : `${entries.length} requests`}</span>
      </div>
      <ListState load={load} count={newest.length} what="the request log" empty={<p className="empty-text">{running ? "Waiting for the first request." : "Start the server to receive requests."}</p>} onRetry={onRetry}>
        <ul onKeyDown={moveByArrows(".mock-hit")}>
          {newest.map((entry) => (
            <li key={entry.id}>
              <button type="button" className={arrived(entry.at_ms) ? "mock-hit row-new" : "mock-hit"} onClick={() => onOpen(entry.id)}>
                <MethodBadge method={entry.method} />
                <span className="mock-hit-path">{entry.path}</span>
                <span className={`mock-tone-${statusTone(entry.status)}`}>{entry.status}</span>
                <span>{`${entry.duration_ms} ms`}</span>
                <span className="mock-hit-age">{relativeTime(entry.at_ms, now)}</span>
              </button>
            </li>
          ))}
        </ul>
      </ListState>
    </section>
  );
}
