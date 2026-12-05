import { lazy, useState } from "react";
import { useCollectionsStore } from "../features/collections/collectionsStore";
import { NameDialog } from "../features/collections/NameDialog";
import { NoJourney } from "../features/journeys/JourneyStates";
import { NoMock } from "../features/mocks/MockStates";
import { NoListener } from "../features/webhooks/WebhookStates";
import { Button } from "../ui/Button";
import { LazyScreen } from "../ui/LazyScreen";
import { shortcutLabel } from "../ui/platform";
import { useLayoutStore } from "./layoutStore";
import { MODULE_META } from "./modules";
import { DiscardDialog } from "./DiscardDialog";
import { TAB_PANEL_ID, tabButtonId } from "./TabStrip";
import { useTabsStore, type Tab } from "./tabsStore";

// Each screen's code, with the editor and canvas libraries it brings, is loaded when first opened.
const RequestEditor = lazy(() => import("../features/request/RequestEditor").then((m) => ({ default: m.RequestEditor })));
const MockTab = lazy(() => import("../features/mocks/MockTab").then((m) => ({ default: m.MockTab })));
const WebhookTab = lazy(() => import("../features/webhooks/WebhookTab").then((m) => ({ default: m.WebhookTab })));
const JourneyTab = lazy(() => import("../features/journeys/JourneyTab").then((m) => ({ default: m.JourneyTab })));

function Welcome() {
  return (
    <div className="welcome">
      <h1>Welcome to Papan</h1>
      <p>Build, send and inspect API requests. Open a tab to get started.</p>
      <ul>
        <li>{shortcutLabel("1")} to {shortcutLabel("4")} Switch module</li>
        <li>{shortcutLabel("N")} New tab</li>
        <li>{shortcutLabel("W")} Close tab</li>
        <li>{shortcutLabel("B")} Toggle sidebar</li>
        <li>{shortcutLabel("S")} Save request</li>
        <li>{shortcutLabel("Enter")} Send request</li>
      </ul>
    </div>
  );
}

function NoRequest() {
  const newTab = useTabsStore((s) => s.newTab);
  const [naming, setNaming] = useState(false);
  return (
    <div className="empty-state">
      <h1>{MODULE_META.requests.emptyText}</h1>
      <p>Create a request, or import a Postman collection from the sidebar to start from existing ones.</p>
      <div className="empty-actions">
        <Button variant="primary" label="New request" onClick={() => void newTab()} />
        <Button label="New collection" onClick={() => setNaming(true)} />
      </div>
      {naming ? (
        <NameDialog
          title="New Collection"
          initialName=""
          submitLabel="Create"
          onSubmit={async (name) => (await useCollectionsStore.getState().create(name)) !== null}
          onClose={() => setNaming(false)}
        />
      ) : null}
    </div>
  );
}

function renderTab(tab: Tab) {
  if (tab.kind === "journey" && tab.journey) {
    return (
      <JourneyTab
        key={tab.id}
        tabId={tab.id}
        collectionId={tab.journey.collectionId}
        file={tab.journey.file}
      />
    );
  }
  if (tab.kind === "mock" && tab.mock) {
    return (
      <MockTab
        key={tab.id}
        tabId={tab.id}
        collectionId={tab.mock.collectionId}
        file={tab.mock.file}
      />
    );
  }
  if (tab.kind === "webhook" && tab.webhookId)
    return <WebhookTab key={tab.id} webhookId={tab.webhookId} />;
  if (tab.kind === "welcome" || !tab.location) return <Welcome />;
  return <RequestEditor key={tab.id} tabId={tab.id} location={tab.location} />;
}

export function TabPanel() {
  const tabs = useTabsStore((s) => s.tabs);
  const activeTabId = useTabsStore((s) => s.activeTabId);
  const module = useLayoutStore((s) => s.activeModule);
  const active = tabs.find((t) => t.id === activeTabId);

  if (!active) {
    const { emptyText } = MODULE_META[module];
    return (
      <div role="tabpanel" id={TAB_PANEL_ID} aria-label={emptyText} className="tabpanel">
        {module === "requests" ? <NoRequest /> : module === "mocks" ? <NoMock /> : module === "webhooks" ? <NoListener /> : <NoJourney />}
      </div>
    );
  }

  // Only the requests module has a tab strip to be labelled by.
  const inStrip = module === "requests";
  return (
    <div
      role="tabpanel"
      id={TAB_PANEL_ID}
      aria-labelledby={inStrip ? tabButtonId(active.id) : undefined}
      aria-label={inStrip ? undefined : active.title}
      className="tabpanel"
    >
      <LazyScreen key={active.id}>{renderTab(active)}</LazyScreen>
      <DiscardDialog />
    </div>
  );
}
