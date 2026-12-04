import { PendingState } from "../../ui/PendingState";
import { combinedState, keyedState } from "../../ui/loadState";
import { useState } from "react";
import { Button } from "../../ui/Button";
import { listLoad, useCollectionsStore } from "../collections/collectionsStore";
import { NameDialog } from "../collections/NameDialog";
import { createMock, useMockCollections } from "./mockActions";
import { useMockStore } from "./mockStore";

const WHAT = "A mock server answers on a local port with responses you define.";

/** The main area of the Mocks module with no mock open. */
export function NoMock() {
  const collections = useMockCollections();
  const hasMocks = useMockStore((s) => collections.some((c) => (s.byCollection[c.id]?.length ?? 0) > 0));
  const [naming, setNaming] = useState(false);
  const first = collections[0];
  const status = useCollectionsStore((s) => s.status);
  const byCollection = useMockStore((s) => s.byCollection);
  const listFailed = useMockStore((s) => s.listFailed);
  const load = combinedState([listLoad(status), ...collections.map((c) => keyedState(byCollection[c.id], listFailed[c.id]))]);

  if (!hasMocks && load !== "ready") {
    const retry = () => {
      if (status === "failed") void useCollectionsStore.getState().load();
      for (const c of collections) void useMockStore.getState().load(c.id);
    };
    return <PendingState title="Mock servers" load={load} what="mock servers" onRetry={retry} />;
  }

  if (hasMocks) {
    return (
      <div className="empty-state">
        <h1>No mock server open</h1>
        <p>Select a mock server in the sidebar.</p>
      </div>
    );
  }
  return (
    <div className="empty-state">
      <h1>No mock servers yet</h1>
      <p>{first ? WHAT : `${WHAT} It is kept in a collection, so create one first.`}</p>
      <div className="empty-actions">
        {first ? (
          <Button variant="primary" label="New mock server" onClick={() => void createMock(first.id)} />
        ) : (
          <Button variant="primary" label="New collection" onClick={() => setNaming(true)} />
        )}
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

export function UnreadableMock({ message, onRetry }: { readonly message: string; readonly onRetry: () => void }) {
  return (
    <div className="empty-state" role="alert">
      <h1>This mock could not be opened</h1>
      <p>{message}</p>
      <div className="empty-actions">
        <Button label="Retry" onClick={onRetry} />
      </div>
    </div>
  );
}
