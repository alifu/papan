import { useEffect, useState } from "react";
import type { MockLogEntry } from "../../ipc/bindings";
import { LiveDot } from "../../ui/LiveDot";
import { MethodBadge } from "../../ui/MethodBadge";
import { statusTone } from "../../ui/statusTone";
import { relativeTime } from "../history/relativeTime";

export const LIVE_ROWS = 3;
/** How often the "ago" times are worked out again. */
const CLOCK_MS = 15_000;

function useNow(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), CLOCK_MS);
    return () => clearInterval(timer);
  }, []);
  return now;
}

export interface LiveLogProps {
  /** Newest last. */
  readonly entries: readonly MockLogEntry[];
  readonly running: boolean;
  readonly onOpen: (id: number) => void;
}

/** The newest hits, under the editor. */
export function LiveLog({ entries, running, onOpen }: LiveLogProps) {
  const now = useNow();
  const newest = entries.slice(-LIVE_ROWS).reverse();
  return (
    <section className="mock-live" aria-label="Live log">
      <div className="mock-live-head">
        <h2>Live log</h2>
        <LiveDot live={running} />
        <span>{entries.length === 1 ? "1 request" : `${entries.length} requests`}</span>
      </div>
      {newest.length === 0 ? (
        <p className="empty-text">{running ? "Waiting for the first request." : "Start the server to receive requests."}</p>
      ) : (
        <ul>
          {newest.map((entry) => (
            <li key={entry.id}>
              <button type="button" className="mock-hit" onClick={() => onOpen(entry.id)}>
                <MethodBadge method={entry.method} />
                <span className="mock-hit-path">{entry.path}</span>
                <span className={`mock-tone-${statusTone(entry.status)}`}>{entry.status}</span>
                <span>{`${entry.duration_ms} ms`}</span>
                <span className="mock-hit-age">{relativeTime(entry.at_ms, now)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
