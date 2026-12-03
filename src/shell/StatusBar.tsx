import { useMockStore } from "../features/mocks/mockStore";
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
  const mocks = Object.entries(byCollection).flatMap(([collectionId, list]) =>
    list.filter((m) => m.running).map((mock) => ({ collectionId, mock })),
  );
  const listening = listeners.filter((l) => l.running);

  if (mocks.length === 0 && listening.length === 0) return <span role="status">Ready</span>;
  return (
    <>
      {mocks.map(({ collectionId, mock }) => (
        <button
          key={`${collectionId}/${mock.file}`}
          type="button"
          className="statusbar-item"
          onClick={() => useTabsStore.getState().openMock(collectionId, mock.file, mock.name)}
        >
          <span className="status-dot" aria-hidden="true" />
          {`Mock · ${mock.name} :${portOf(mock.url, mock.port)}`}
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
