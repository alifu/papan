import { useState } from "react";
import { Button } from "../../ui/Button";
import { useCollectionsStore } from "../collections/collectionsStore";
import { NameDialog } from "../collections/NameDialog";
import { createMock, useMockCollections } from "./mockActions";
import { portInUse } from "./mockState";
import { useMockStore } from "./mockStore";

const WHAT = "A mock server answers on a local port with responses you define.";

/** The main area of the Mocks module with no mock open. */
export function NoMock() {
  const collections = useMockCollections();
  const hasMocks = useMockStore((s) => collections.some((c) => (s.byCollection[c.id]?.length ?? 0) > 0));
  const [naming, setNaming] = useState(false);
  const first = collections[0];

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

export function StartFailure({ message, onChangePort }: { readonly message: string; readonly onChangePort: () => void }) {
  const port = portInUse(message);
  return (
    <div className="mock-banner" role="alert">
      <div>
        <strong>{port === null ? "The server could not start" : `Port ${port} is already in use`}</strong>
        <p>{port === null ? message : "Another process is listening on it. Stop that process, or pick another port."}</p>
      </div>
      {port === null ? null : <Button label="Change port" onClick={onChangePort} />}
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
