import { moveByArrows } from "../../ui/listKeys";
import { Button } from "../../ui/Button";
import { Menu } from "../../ui/Menu";
import { MethodBadge } from "../../ui/MethodBadge";
import { useMockDraftStore } from "./mockDraftStore";
import { endpointLabel, type MRoute } from "./mockModel";
import { bucketItems } from "./mockState";

const badgeOf = (route: MRoute): string =>
  route.kind === "crud" ? "DATA" : route.kind === "ws" ? "WS" : route.method.toUpperCase();

const itemsText = (value: string): string => {
  const count = bucketItems(value);
  if (count === null) return "not a list";
  return count === 1 ? "1 item" : `${count} items`;
};

/** The routes and data buckets of the open mock. */
export function MockOutline({ mockId }: { readonly mockId: string }) {
  const entry = useMockDraftStore((s) => s.entries[mockId]);
  if (!entry) return null;
  const { draft, selected, view } = entry;
  const store = useMockDraftStore.getState();
  return (
    <div className="mock-outline">
      <div className="mock-outline-head">
        <h3>{`Routes ${draft.routes.length}`}</h3>
        <Menu
          label="Add route"
          icon="plus"
          items={[
            { label: "HTTP route", onSelect: () => store.addRoute(mockId, "http") },
            { label: "Data route", onSelect: () => store.addRoute(mockId, "crud") },
            { label: "WebSocket route", onSelect: () => store.addRoute(mockId, "ws") },
          ]}
        />
      </div>
      <ul onKeyDown={moveByArrows(".mock-outline-item")} aria-label="Routes" className="mock-outline-list">
        {draft.routes.map((route, index) => (
          <li key={route.id}>
            <button
              type="button"
              className="mock-outline-item"
              aria-label={`${endpointLabel(route)}${route.enabled ? "" : " (off)"}`}
              aria-current={view === "route" && index === selected}
              onClick={() => store.select(mockId, index)}
            >
              <span aria-hidden="true">
                <MethodBadge method={badgeOf(route)} />
              </span>
              <span className="mock-outline-path">{`/${route.endpoint.replace(/^\/+/, "")}`}</span>
              {route.enabled ? null : <span className="mock-outline-note">off</span>}
            </button>
          </li>
        ))}
      </ul>
      <div className="mock-outline-head">
        <h3>Data buckets</h3>
        <Button icon="database" aria-label="Edit data buckets" onClick={() => store.show(mockId, "data")} />
      </div>
      <ul onKeyDown={moveByArrows(".mock-outline-item")} aria-label="Data buckets" className="mock-outline-list">
        {draft.data.map((bucket) => {
          const items = itemsText(bucket.value ?? "[]");
          return (
            <li key={bucket.id}>
              <button
                type="button"
                className="mock-outline-item"
                aria-label={`${bucket.name}, ${items}`}
                aria-current={view === "data"}
                onClick={() => store.show(mockId, "data")}
              >
                <span className="mock-outline-path">{bucket.name}</span>
                <span className="mock-outline-note">{items}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
