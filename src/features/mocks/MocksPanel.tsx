import { CollectionsPending } from "../collections/CollectionsPending";
import { ListState } from "../../ui/ListState";
import { keyedState } from "../../ui/loadState";
import { moveByArrows } from "../../ui/listKeys";
import type { MockSummary } from "../../ipc/bindings";
import { useTabsStore } from "../../shell/tabsStore";
import { LiveDot } from "../../ui/LiveDot";
import { Menu } from "../../ui/Menu";
import { Toggle } from "../../ui/Toggle";
import { createMock, deleteMockFile, exportMockFile, importMockFile, mockFromRequests, useMockCollections } from "./mockActions";
import { MockOutline } from "./MockOutline";
import { addressText, serverState } from "./mockState";
import { mockKey, useMockStore } from "./mockStore";
import "./mocks.css";

const NO_MOCKS: readonly never[] = [];

function ServerCard({ collectionId, mock, active }: { readonly collectionId: string; readonly mock: MockSummary; readonly active: boolean }) {
  const key = mockKey(collectionId, mock.file);
  const starting = useMockStore((s) => s.starting[key] ?? false);
  const failure = useMockStore((s) => s.startErrors[key]);
  const lastHit = useMockStore((s) => s.logs[key]?.[s.logs[key].length - 1]?.id);
  const state = serverState(mock, starting, failure);
  const line = `${addressText(mock)} · ${state.word}`;
  const run = (on: boolean) => {
    const store = useMockStore.getState();
    void (on ? store.start(collectionId, mock.file) : store.stop(collectionId, mock.file));
  };
  return (
    <li className={active ? "mock-server mock-server-active" : "mock-server"}>
      <button
        type="button"
        className="mock-server-open"
        aria-label={`${mock.name}, ${line}`}
        aria-current={active}
        title={mock.error ?? undefined}
        onClick={() => useTabsStore.getState().openMock(collectionId, mock.file, mock.name)}
      >
        <span className="mock-server-name">
          <LiveDot live={state.kind === "running"} beat={lastHit} />
          <span>{mock.name}</span>
        </span>
        <span className={`mock-server-line mock-state-${state.kind}`}>{line}</span>
      </button>
      <span className="mock-server-controls">
        {state.kind === "unreadable" ? null : (
          <Toggle label={`Run ${mock.name}`} checked={state.kind === "running" || starting} disabled={starting} onChange={run} />
        )}
        <Menu
          label={`Actions for ${mock.name}`}
          icon="chevron-down"
          items={[
            { label: "Export as Mockers…", disabled: Boolean(mock.error), onSelect: () => void exportMockFile(collectionId, mock.file) },
            { label: "Delete", onSelect: () => void deleteMockFile(collectionId, mock.file) },
          ]}
        />
      </span>
    </li>
  );
}

/** Sidebar > Mocks: each collection's mock servers, then the routes and data of the open one. */
export function MocksPanel() {
  const collections = useMockCollections();
  const byCollection = useMockStore((s) => s.byCollection);
  const listFailed = useMockStore((s) => s.listFailed);
  const open = useTabsStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.mock);

  if (collections.length === 0) return <CollectionsPending count={0} none={<p className="empty-text">No mock servers yet. Open a collection to add one.</p>} />;

  return (
    <div className="mocks-panel">
      {collections.map((collection) => {
        const mocks = byCollection[collection.id] ?? NO_MOCKS;
        return (
          <section key={collection.id} aria-label={`Mocks of ${collection.name}`}>
            <div className="mock-collection">
              <span>{collection.name}</span>
              <Menu
                label={`Add a mock to ${collection.name}`}
                icon="plus"
                items={[
                  { label: "New mock", onSelect: () => void createMock(collection.id) },
                  { label: "From the collection's requests", onSelect: () => void mockFromRequests(collection.id) },
                  { label: "Mockers file…", onSelect: () => void importMockFile(collection.id, "mockers") },
                  { label: "OpenAPI file…", onSelect: () => void importMockFile(collection.id, "openapi") },
                ]}
              />
            </div>
            <ListState load={keyedState(byCollection[collection.id], listFailed[collection.id])} count={mocks.length} what="mock servers" empty={<p className="empty-text">No mock servers yet.</p>} onRetry={() => void useMockStore.getState().load(collection.id)} />
            <ul onKeyDown={moveByArrows(".mock-server-open")} className="mock-servers" aria-label={`Mock servers of ${collection.name}`}>
              {mocks.map((mock) => (
                <ServerCard
                  key={mock.file}
                  collectionId={collection.id}
                  mock={mock}
                  active={open?.collectionId === collection.id && open.file === mock.file}
                />
              ))}
            </ul>
          </section>
        );
      })}
      {open ? <MockOutline mockId={mockKey(open.collectionId, open.file)} /> : null}
    </div>
  );
}
