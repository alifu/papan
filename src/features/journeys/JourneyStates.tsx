import { PendingState } from "../../ui/PendingState";
import { combinedState, keyedState } from "../../ui/loadState";
import { useEffect } from "react";
import { useTabsStore } from "../../shell/tabsStore";
import { Button } from "../../ui/Button";
import { reportError } from "../../ui/toastStore";
import { listLoad, useCollectionsStore } from "../collections/collectionsStore";
import * as api from "./api";
import { newJourney } from "./journeyModel";
import { useJourneyStore } from "./journeyStore";

/** The collections that can hold journeys, with their journeys loaded. */
export function useJourneyCollections() {
  const trees = useCollectionsStore((s) => s.trees);
  const available = trees.filter((t) => t.collection.available);
  const ids = available.map((t) => t.collection.id).join(",");
  useEffect(() => {
    ids
      .split(",")
      .filter(Boolean)
      .forEach((id) => void useJourneyStore.getState().load(id));
  }, [ids]);
  return available.map((t) => t.collection);
}

export async function createJourney(collectionId: string): Promise<void> {
  try {
    const made = await api.saveJourney(collectionId, null, newJourney("New journey"));
    await useJourneyStore.getState().load(collectionId);
    useTabsStore.getState().openJourney(collectionId, made.file, made.name);
  } catch (err) {
    reportError(err);
  }
}

/** The main area of the Journeys module with no journey open. */
export function NoJourney() {
  const collections = useJourneyCollections();
  const count = useJourneyStore((s) => collections.reduce((sum, c) => sum + (s.byCollection[c.id]?.length ?? 0), 0));
  const first = collections[0];
  const status = useCollectionsStore((s) => s.status);
  const byCollection = useJourneyStore((s) => s.byCollection);
  const listFailed = useJourneyStore((s) => s.listFailed);
  const load = combinedState([listLoad(status), ...collections.map((c) => keyedState(byCollection[c.id], listFailed[c.id]))]);
  if (count === 0 && load !== "ready") {
    const retry = () => {
      if (status === "failed") void useCollectionsStore.getState().load();
      for (const c of collections) void useJourneyStore.getState().load(c.id);
    };
    return <PendingState title="Journeys" load={load} what="journeys" onRetry={retry} />;
  }
  if (!first) {
    return (
      <div className="empty-state">
        <h1>No collection open</h1>
        <p>A journey is saved inside a collection. Open or create one first.</p>
      </div>
    );
  }
  if (count > 0) {
    return (
      <div className="empty-state">
        <h1>No journey open</h1>
        <p>Select a journey in the sidebar.</p>
      </div>
    );
  }
  return (
    <div className="empty-state">
      <h1>No journeys yet</h1>
      <p>A journey runs requests in order and passes values from one step to the next.</p>
      <div className="empty-actions">
        <Button variant="primary" label="New journey" onClick={() => void createJourney(first.id)} />
      </div>
    </div>
  );
}

export function UnreadableJourney({ message, onRetry }: { readonly message: string; readonly onRetry: () => void }) {
  return (
    <div className="empty-state">
      <h1>This journey could not be read</h1>
      <p>{message}</p>
      <div className="empty-actions">
        <Button label="Retry" onClick={onRetry} />
      </div>
    </div>
  );
}
