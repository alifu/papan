import { useEffect, useState } from "react";
import { useCollectionsStore } from "../features/collections/collectionsStore";
import { useActiveLocation } from "../features/environments/useActiveLocation";
import * as git from "../features/git/api";
import { useDialogsStore } from "./dialogsStore";

export interface GitSummary {
  readonly collectionId: string;
  readonly text: string;
}

const UNAVAILABLE = "Git status unavailable";
const changes = (count: number): string => (count === 1 ? "1 change" : `${count} changes`);

/** Branch and change count of the active tab's collection; null when it is not a repository. */
export function useGitSummary(): GitSummary | null {
  const location = useActiveLocation();
  const collectionId = location?.scope === "collection" ? location.collection_id : null;
  // Read again when files change on disk, and after a dialog (commit, pull, switch) closes.
  const trees = useCollectionsStore((s) => s.trees);
  const dialog = useDialogsStore((s) => s.open);
  const [summary, setSummary] = useState<GitSummary | null>(null);

  useEffect(() => {
    if (!collectionId) return;
    let active = true;
    git
      .status(collectionId)
      .then((s) => {
        if (!active) return;
        const text = `${s.branch ?? "detached"} · ${changes(s.files.length)}`;
        setSummary(s.is_repo ? { collectionId, text } : null);
      })
      // The git dialog this item opens reports the reason.
      .catch(() => active && setSummary({ collectionId, text: UNAVAILABLE }));
    return () => {
      active = false;
    };
  }, [collectionId, trees, dialog]);

  return summary?.collectionId === collectionId ? summary : null;
}
