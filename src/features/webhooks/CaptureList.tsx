import { ListState } from "../../ui/ListState";
import type { LoadState } from "../../ui/loadState";
import { moveByArrows } from "../../ui/listKeys";
import { useState } from "react";
import type { CaptureSummary } from "../../ipc/bindings";
import { Button } from "../../ui/Button";
import { MethodBadge } from "../../ui/MethodBadge";
import { formatSize } from "../response/size";

const pad = (n: number): string => String(n).padStart(2, "0");

export function formatTime(atMs: number | null): string {
  if (atMs === null) return "";
  const d = new Date(atMs);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

const detailLine = (c: CaptureSummary): string =>
  [formatTime(c.at_ms), formatSize(c.size), c.content_type].filter(Boolean).join(" · ");

export interface CaptureListProps {
  readonly captures: readonly CaptureSummary[];
  readonly selectedId: string | null;
  readonly fresh: readonly string[];
  readonly unmatched: number;
  /** What to say when nothing has been captured. */
  readonly emptyText: string;
  readonly load?: LoadState;
  readonly onRetry?: () => void;
  readonly onSelect: (id: string) => void;
}

export function CaptureList({ captures, selectedId, fresh, unmatched, emptyText, onSelect, load = "ready", onRetry = () => {} }: CaptureListProps) {
  const [filtering, setFiltering] = useState(false);
  const [query, setQuery] = useState("");
  const wanted = filtering ? query.trim().toLowerCase() : "";
  const shown = captures.filter((c) => `${c.method} ${c.path} ${c.content_type}`.toLowerCase().includes(wanted));
  return (
    <div className="capture-column">
      <div className="capture-column-head">
        <h2>Captures</h2>
        {unmatched > 0 ? <span>{`${unmatched} unmatched`}</span> : null}
        <Button icon="filter" aria-label="Filter captures" aria-pressed={filtering} onClick={() => setFiltering(!filtering)} />
      </div>
      {filtering ? (
        <input type="search" aria-label="Filter captures" placeholder="Method, path or type" value={query} autoFocus onChange={(e) => setQuery(e.target.value)} />
      ) : null}
      <ListState load={load} count={captures.length} what="captures" empty={<p className="empty-text">{emptyText}</p>} onRetry={onRetry}>
        {shown.length === 0 ? <p className="empty-text">No matches.</p> : null}
      </ListState>
      <ul onKeyDown={moveByArrows(".capture-row")} className="capture-list" aria-label="Captured requests">
        {shown.map((c) => (
          <li key={c.id}>
            <button type="button" className={fresh.includes(c.id) ? "capture-row row-new" : "capture-row"} aria-current={c.id === selectedId} onClick={() => onSelect(c.id)}>
              <span className="capture-top">
                <MethodBadge method={c.method} />
                <span className="capture-path">{c.path}</span>
                {fresh.includes(c.id) ? <span className="capture-new">new</span> : null}
              </span>
              <span className="capture-meta">{detailLine(c)}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
