import { journeyKey, useJourneyStore } from "../features/journeys/journeyStore";
import { serverState } from "../features/mocks/mockState";
import { mockKey, useMockStore } from "../features/mocks/mockStore";
import { listenerState } from "../features/webhooks/listenerState";
import { useWebhookStore } from "../features/webhooks/webhookStore";
import { Icon } from "../ui/icons";
import { useDialogsStore } from "./dialogsStore";
import { useTabsStore } from "./tabsStore";
import { useAppInfo } from "./useAppInfo";
import { useGitSummary } from "./useGitSummary";

const portOf = (url: string | null, fallback: number): string => (url ? new URL(url).port : String(fallback));
const captures = (count: number): string => (count === 1 ? "1 capture" : `${count} captures`);

/** One button per running mock server and webhook listener; each opens that service. */
function Services() {
  const byCollection = useMockStore((s) => s.byCollection);
  const listeners = useWebhookStore((s) => s.listeners);
  const starting = useMockStore((s) => s.starting);
  const startErrors = useMockStore((s) => s.startErrors);
  const mocks = Object.entries(byCollection).flatMap(([collectionId, list]) =>
    list.flatMap((mock) => {
      const key = mockKey(collectionId, mock.file);
      const state = serverState(mock, starting[key] ?? false, startErrors[key]);
      return state.kind === "stopped" || state.kind === "unreadable" ? [] : [{ collectionId, mock, state }];
    }),
  );
  const listenerErrors = useWebhookStore((s) => s.startErrors);
  const listening = listeners.filter((l) => l.running);
  const failed = listeners.filter((l) => listenerState(l, listenerErrors[l.config.id]).kind === "failed");

  const journeys = useJourneyStore((s) => s.byCollection);
  const runs = useJourneyStore((s) => s.runs);
  const running = Object.entries(journeys).flatMap(([collectionId, list]) =>
    list.filter((j) => runs[journeyKey(collectionId, j.file)]?.running).map((journey) => ({ collectionId, journey })),
  );

  if (mocks.length === 0 && listening.length === 0 && failed.length === 0 && running.length === 0) return <span role="status">Ready</span>;
  return (
    <>
      {mocks.map(({ collectionId, mock, state }) => (
        <button
          key={`${collectionId}/${mock.file}`}
          type="button"
          className={`statusbar-item statusbar-item-${state.kind}`}
          onClick={() => useTabsStore.getState().openMock(collectionId, mock.file, mock.name)}
        >
          <span className="status-dot" aria-hidden="true" />
          {`Mock · ${mock.name} ${state.kind === "running" ? `:${portOf(mock.url, mock.port)}` : state.kind}`}
        </button>
      ))}
      {running.map(({ collectionId, journey }) => (
        <button
          key={journeyKey(collectionId, journey.file)}
          type="button"
          className="statusbar-item statusbar-item-starting"
          onClick={() => useTabsStore.getState().openJourney(collectionId, journey.file, journey.name)}
        >
          <span className="status-dot" aria-hidden="true" />
          {`Journey · ${journey.name} running`}
        </button>
      ))}
      {failed.map(({ config }) => (
        <button
          key={config.id}
          type="button"
          className="statusbar-item statusbar-item-failed"
          onClick={() => useTabsStore.getState().openWebhook(config.id, config.name)}
        >
          <span className="status-dot" aria-hidden="true" />
          {`${config.name} failed`}
        </button>
      ))}
      {listening.map(({ config, url, captured }) => (
        <button
          key={config.id}
          type="button"
          className="statusbar-item"
          onClick={() => useTabsStore.getState().openWebhook(config.id, config.name)}
        >
          <Icon name="webhook" />
          {`${config.name} :${portOf(url, config.port)} · ${captures(captured)}`}
        </button>
      ))}
    </>
  );
}

export function StatusBar() {
  const appInfo = useAppInfo();
  const git = useGitSummary();
  const version = appInfo.status === "ready" ? `${appInfo.info.name} ${appInfo.info.version}` : "";

  return (
    <footer className="statusbar">
      <div className="statusbar-services">
        {appInfo.status === "error" ? (
          <span role="alert" className="statusbar-error">
            {appInfo.message}
          </span>
        ) : (
          <Services />
        )}
      </div>
      {git ? (
        <button
          type="button"
          className="statusbar-item"
          onClick={() => useDialogsStore.getState().show("git", git.collectionId)}
        >
          <Icon name="git" />
          {git.text}
        </button>
      ) : null}
      <span className="statusbar-info">{version}</span>
    </footer>
  );
}
