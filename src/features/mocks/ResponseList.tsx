import { moveByArrows } from "../../ui/listKeys";
import { Button } from "../../ui/Button";
import { statusTone } from "../../ui/statusTone";
import type { MResponse, MRoute } from "./mockModel";
import { ruleSummary } from "./mockState";

export const MAX_RESPONSES = 50;

const badgeOf = (route: MRoute, response: MResponse): string | null => {
  if (response.default) return "Default";
  if (route.mode === "random") return "Random";
  return route.mode === "sequential" ? "In turn" : null;
};

export interface ResponseListProps {
  readonly route: MRoute;
  readonly selected: number;
  readonly onSelect: (index: number) => void;
  readonly onAdd: () => void;
}

export function ResponseList({ route, selected, onSelect, onAdd }: ResponseListProps) {
  return (
    <div className="mock-responses">
      <div className="mock-subhead">
        <h2>Responses</h2>
        <Button icon="plus" aria-label="Add response" disabled={route.responses.length >= MAX_RESPONSES} onClick={onAdd} />
      </div>
      <ul onKeyDown={moveByArrows("li > button")}>
        {route.responses.map((response, index) => {
          const badge = badgeOf(route, response);
          const summary = ruleSummary(response);
          return (
            <li key={response.id}>
              <button
                type="button"
                className="mock-card"
                aria-label={`Response ${index + 1}, ${response.status} ${response.label}`.trim()}
                aria-current={index === selected}
                onClick={() => onSelect(index)}
              >
                <span className="mock-card-top">
                  <span className={`mock-status mock-tone-${statusTone(response.status)}`}>{response.status}</span>
                  <span className="mock-card-label">{response.label || `Response ${index + 1}`}</span>
                  {badge ? <span className="mock-badge">{badge}</span> : null}
                </span>
                <span className="mock-card-rule" title={summary}>{summary}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
