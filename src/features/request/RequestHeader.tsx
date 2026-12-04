import { Button } from "../../ui/Button";
import { useCollectionsStore } from "../collections/collectionsStore";
import { copyAsCurl } from "../curl/copyAsCurl";
import type { RequestLocation } from "../locations";

export interface RequestHeaderProps {
  readonly location: RequestLocation;
  readonly title: string;
  readonly dirty: boolean;
  /** cURL cannot express WebSocket or gRPC calls. */
  readonly canCopy: boolean;
  readonly onSave: () => void;
}

/** Where the request lives, its name and file, and the actions on the request as a whole. */
export function RequestHeader({ location, title, dirty, canCopy, onSave }: RequestHeaderProps) {
  const collectionName = useCollectionsStore((s) =>
    location.scope === "collection" ? s.trees.find((t) => t.collection.id === location.collection_id)?.collection.name : undefined,
  );
  const folders = location.scope === "collection" ? location.path.split("/").slice(0, -1) : [];
  const trail = location.scope === "scratch" ? "Scratch" : [collectionName ?? "Collection", ...folders].join(" / ");

  return (
    <header className="request-header">
      <div className="request-title">
        <p className="request-trail">{trail}</p>
        <div className="request-name">
          <h1>{title}</h1>
          {location.scope === "collection" ? <span className="request-file" title="File">{location.path}</span> : null}
        </div>
      </div>
      {canCopy ? <Button icon="copy" label="Copy as cURL" onClick={() => void copyAsCurl()} /> : null}
      <Button label="Save" disabled={!dirty} onClick={onSave} />
    </header>
  );
}
