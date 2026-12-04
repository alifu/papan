import type { CollectionTree, RequestContent, ScratchItem, TreeNode } from "../ipc/bindings";
import { kindBadge } from "../features/collections/requestKind";
import type { RequestLocation } from "../features/locations";

function findNode(nodes: readonly TreeNode[], path: string): TreeNode | null {
  for (const node of nodes) {
    if (node.path === path) return node;
    const below = findNode(node.children, path);
    if (below) return below;
  }
  return null;
}

/** The method label of a request tab. Falls back to the lists for a tab not opened since launch. */
export function tabBadge(
  location: RequestLocation,
  content: RequestContent | null,
  scratch: readonly ScratchItem[],
  trees: readonly CollectionTree[],
): string | null {
  if (content) return kindBadge(content.kind, content.method);
  if (location.scope === "scratch") {
    const item = scratch.find((s) => s.id === location.id);
    return item ? kindBadge(item.kind, item.method) : null;
  }
  const tree = trees.find((t) => t.collection.id === location.collection_id);
  const node = tree ? findNode(tree.children, location.path) : null;
  return node ? kindBadge(node.request_kind, node.method) : null;
}
