import { PendingState } from "../../ui/PendingState";
import { keyedState } from "../../ui/loadState";
import { useEffect, useState } from "react";
import { useTabsStore } from "../../shell/tabsStore";
import { Button } from "../../ui/Button";
import { reportError, showToast } from "../../ui/toastStore";
import { copyText } from "../response/clipboard";
import * as api from "./api";
import { DataEditor } from "./DataEditor";
import { FallbackEditor } from "./FallbackEditor";
import { LiveLog } from "./LiveLog";
import { isDirty, useMockDraftStore, type DraftEntry } from "./mockDraftStore";
import { MockHeader } from "./MockHeader";
import { MockLog } from "./MockLog";
import { draftProblem, replaceAt, routeFromRequest, type MEnv } from "./mockModel";
import { MockSettings } from "./MockSettings";
import { StartFailure } from "../StartFailure";
import { UnreadableMock } from "./MockStates";
import { addressText, serverState } from "./mockState";
import { mockKey, useMockStore } from "./mockStore";
import { RouteEditor } from "./RouteEditor";
import "./mocks.css";

const NO_ENTRIES: readonly never[] = [];
const NO_MOCKS: readonly never[] = [];

export interface MockTabProps {
  readonly collectionId: string;
  readonly file: string;
  readonly tabId: string;
}

const withPrefix = (url: string, prefix: string): string => {
  const trimmed = prefix.replace(/^\/+|\/+$/g, "");
  return trimmed ? `${url}/${trimmed}` : url;
};

/** Saves, starts and stops the open mock. */
function useMockCommands({ collectionId, file, tabId }: MockTabProps, entry: DraftEntry | undefined) {
  const key = mockKey(collectionId, file);

  const save = async (): Promise<boolean> => {
    if (!entry) return false;
    const problem = draftProblem(entry.draft);
    if (problem) {
      showToast({ kind: "error", message: problem });
      return false;
    }
    try {
      await api.saveMock(collectionId, file, entry.draft);
      useMockDraftStore.getState().markSaved(key, entry.draft);
      useTabsStore.getState().retitleTab(tabId, entry.draft.name);
      await useMockStore.getState().load(collectionId);
      return true;
    } catch (err) {
      reportError(err);
      return false;
    }
  };

  const toggle = async (running: boolean) => {
    if (running) return useMockStore.getState().stop(collectionId, file);
    if (entry && isDirty(entry) && !(await save())) return;
    await useMockStore.getState().start(collectionId, file);
  };

  return { save, toggle };
}

export function MockTab(props: MockTabProps) {
  const { collectionId, file } = props;
  const key = mockKey(collectionId, file);
  const entry = useMockDraftStore((s) => s.entries[key]);
  const failure = useMockDraftStore((s) => s.failures[key]);
  const summary = useMockStore((s) => (s.byCollection[collectionId] ?? NO_MOCKS).find((m) => m.file === file));
  const starting = useMockStore((s) => s.starting[key] ?? false);
  const startError = useMockStore((s) => s.startErrors[key]);
  const entries = useMockStore((s) => s.logs[key] ?? NO_ENTRIES);
  const logFailed = useMockStore((s) => s.logFailed[key]);
  const logLoad = keyedState(useMockStore((s) => s.logs[key]), logFailed);
  const reloadLog = () => void useMockStore.getState().loadLog(collectionId, file);
  const [openHit, setOpenHit] = useState<number | null>(null);
  const [focusPort, setFocusPort] = useState(false);
  const commands = useMockCommands(props, entry);

  useEffect(() => {
    void useMockDraftStore.getState().load(collectionId, file);
    void useMockStore.getState().load(collectionId);
    void useMockStore.getState().loadLog(collectionId, file);
  }, [collectionId, file]);

  if (!entry) {
    const reload = () => void useMockDraftStore.getState().load(collectionId, file);
    if (failure) return <UnreadableMock message={failure} onRetry={reload} />;
    return <PendingState title="Mock server" load="loading" what="mock server" onRetry={reload} />;
  }

  const store = useMockDraftStore.getState();
  const { draft, selected, view } = entry;
  const edit = (next: MEnv) => store.edit(key, next);
  const route = draft.routes[selected];
  const state = summary ? serverState(summary, starting, startError) : { kind: "stopped" as const, word: "stopped" };
  const url = summary?.url ? withPrefix(summary.url, draft.prefix) : null;
  const dirty = isDirty(entry);
  const running = state.kind === "running";

  const copyUrl = async () => {
    if (!url) return;
    try {
      await copyText(url);
      showToast({ kind: "info", message: "URL copied." });
    } catch (err) {
      reportError(err);
    }
  };

  const openLog = (id: number | null) => {
    setOpenHit(id);
    store.show(key, "log");
  };

  return (
    <div className="mock-tab">
      <MockHeader
        name={draft.name}
        state={state}
        url={url}
        address={summary ? addressText(summary) : ""}
        latency={draft.latency_ms}
        view={view}
        dirty={dirty}
        onLatency={(latency_ms) => edit({ ...draft, latency_ms })}
        onView={(next) => {
          setOpenHit(null);
          setFocusPort(false);
          store.show(key, next);
        }}
        onCopy={() => void copyUrl()}
        onSave={() => void commands.save()}
        onToggle={() => void commands.toggle(running)}
      />
      {running && dirty ? <p className="mock-hint">Unsaved changes: saving restarts the mock.</p> : null}
      {state.kind === "failed" && startError ? (
        <StartFailure
          subject="server"
          message={startError}
          onChangePort={() => {
            setFocusPort(true);
            store.show(key, "settings");
          }}
        />
      ) : null}
      {view === "settings" ? (
        <div className="mock-page">
          <MockSettings mock={draft} onChange={edit} focusPort={focusPort} />
          <FallbackEditor fallback={draft.fallback} onChange={(fallback) => edit({ ...draft, fallback })} />
        </div>
      ) : view === "data" ? (
        <div className="mock-page">
          <DataEditor
            buckets={draft.data}
            inUse={new Set(draft.routes.filter((r) => r.kind === "crud").map((r) => r.bucket))}
            onChange={(data) => edit({ ...draft, data })}
          />
        </div>
      ) : view === "log" ? (
        <div className="mock-page">
          <MockLog
            entries={entries}
            load={logLoad}
            onRetry={reloadLog}
            initialOpenId={openHit}
            onClear={() => void useMockStore.getState().clearLog(collectionId, file)}
            onCreateRoute={(logged) => {
              edit({ ...draft, routes: [...draft.routes, routeFromRequest(logged, draft.prefix)] });
              store.select(key, draft.routes.length);
            }}
          />
        </div>
      ) : (
        <>
          {route ? (
            <RouteEditor
              key={route.id}
              route={route}
              buckets={draft.data}
              response={entry.response}
              onSelectResponse={(index) => store.selectResponse(key, index)}
              onChange={(next) => edit({ ...draft, routes: replaceAt(draft.routes, selected, next) })}
              onDelete={() => store.removeRoute(key, selected)}
            />
          ) : (
            <div className="empty-state mock-no-route">
              <h2>No routes yet</h2>
              <p>A route answers one method and path.</p>
              <div className="empty-actions">
                <Button label="Add a route" onClick={() => store.addRoute(key, "http")} />
              </div>
            </div>
          )}
          <LiveLog entries={entries} running={running} onOpen={openLog} load={logLoad} onRetry={reloadLog} />
        </>
      )}
    </div>
  );
}
