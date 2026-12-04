import type { ReactNode } from "react";
import { ListState } from "../../ui/ListState";
import { listLoad, useCollectionsStore } from "./collectionsStore";

/** For views built from open collections: until those are read, say so instead of "none open". */
export function CollectionsPending({ count, none }: { readonly count: number; readonly none: ReactNode }) {
  const status = useCollectionsStore((s) => s.status);
  return <ListState load={listLoad(status)} count={count} what="collections" empty={none} onRetry={() => void useCollectionsStore.getState().load()} />;
}
