import { CollectionsPending } from "../collections/CollectionsPending";
import { ListState } from "../../ui/ListState";
import { keyedState } from "../../ui/loadState";
import { moveByArrows } from "../../ui/listKeys";
import type { JourneySummary } from "../../ipc/bindings";
import { useTabsStore } from "../../shell/tabsStore";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/icons";
import { LiveDot } from "../../ui/LiveDot";
import { Menu } from "../../ui/Menu";
import { useNow } from "../../ui/useNow";
import { useJourneyDraftStore } from "./journeyDraftStore";
import { NODE_LABELS, PALETTE } from "./journeyModel";
import { createJourney, useJourneyCollections } from "./JourneyStates";
import { journeyKey, useJourneyStore } from "./journeyStore";
import { runLine } from "./journeyView";
import "./journeys.css";

const NO_JOURNEYS: readonly never[] = [];
const CLOCK_MS = 15_000;

async function remove(collectionId: string, file: string): Promise<void> {
  if (!(await useJourneyStore.getState().remove(collectionId, file))) return;
  useTabsStore.getState().closeJourney(collectionId, file);
  useJourneyDraftStore.getState().drop(journeyKey(collectionId, file));
}

function JourneyCard({ collectionId, journey, active }: { readonly collectionId: string; readonly journey: JourneySummary; readonly active: boolean }) {
  const run = useJourneyStore((s) => s.runs[journeyKey(collectionId, journey.file)]);
  const now = useNow(CLOCK_MS);
  const line = journey.error ? "unreadable" : runLine(journey.nodes, run, Math.max(now, run?.endedAt ?? 0));
  const outcome = run?.running ? "running" : (run?.finished ?? "idle");
  return (
    <li className={active ? "journey-card journey-card-active" : "journey-card"}>
      <button
        type="button"
        className="journey-open"
        aria-label={`${journey.name}, ${line}`}
        aria-current={active}
        title={journey.error ?? undefined}
        onClick={() => useTabsStore.getState().openJourney(collectionId, journey.file, journey.name)}
      >
        <Icon name="journey" />
        <span className="journey-card-text">
          <span className="journey-card-name">{journey.name}</span>
          <span className={`journey-card-line journey-line-${journey.error ? "failed" : outcome}`}>{line}</span>
        </span>
        <span className={`journey-mark journey-mark-${outcome}`}>
          {outcome === "running" ? <LiveDot /> : null}
          {outcome === "passed" ? <Icon name="check" /> : null}
          {outcome === "failed" ? <Icon name="close" /> : null}
        </span>
      </button>
      <span className="journey-card-menu">
        <Menu label={`Actions for ${journey.name}`} icon="chevron-down" items={[{ label: "Delete", onSelect: () => void remove(collectionId, journey.file) }]} />
      </span>
    </li>
  );
}

/** Node types that can be added to the open journey. */
function Palette({ journeyId }: { readonly journeyId: string }) {
  const open = useJourneyDraftStore((s) => journeyId in s.entries);
  if (!open) return null;
  return (
    <section className="journey-palette" aria-label="Node palette">
      <h3>Node palette</h3>
      {PALETTE.map((type) => (
        <Button key={type} icon="plus" label={NODE_LABELS[type]} aria-label={`Add ${NODE_LABELS[type]} node`} onClick={() => useJourneyDraftStore.getState().add(journeyId, type)} />
      ))}
    </section>
  );
}

/** Sidebar > Journeys: each open collection's journeys, then the node palette for the open one. */
export function JourneysPanel() {
  const collections = useJourneyCollections();
  const byCollection = useJourneyStore((s) => s.byCollection);
  const listFailed = useJourneyStore((s) => s.listFailed);
  const open = useTabsStore((s) => s.tabs.find((t) => t.id === s.activeTabId)?.journey);

  if (collections.length === 0) return <CollectionsPending count={0} none={<p className="empty-text">No journeys yet. Open a collection to add one.</p>} />;

  return (
    <div className="journeys-panel">
      {collections.map((collection) => {
        const journeys = byCollection[collection.id] ?? NO_JOURNEYS;
        return (
          <section key={collection.id} aria-label={`Journeys of ${collection.name}`}>
            <div className="journey-collection">
              <span>{collection.name}</span>
              <Button icon="plus" aria-label={`New journey in ${collection.name}`} onClick={() => void createJourney(collection.id)} />
            </div>
            <ListState load={keyedState(byCollection[collection.id], listFailed[collection.id])} count={journeys.length} what="journeys" empty={<p className="empty-text">No journeys yet.</p>} onRetry={() => void useJourneyStore.getState().load(collection.id)} />
            <ul onKeyDown={moveByArrows(".journey-open")} className="journey-list" aria-label={`Journeys of ${collection.name}`}>
              {journeys.map((journey) => (
                <JourneyCard key={journey.file} collectionId={collection.id} journey={journey} active={open?.collectionId === collection.id && open.file === journey.file} />
              ))}
            </ul>
          </section>
        );
      })}
      {open ? <Palette journeyId={journeyKey(open.collectionId, open.file)} /> : null}
    </div>
  );
}
