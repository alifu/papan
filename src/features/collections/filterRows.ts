import type { CollectionTree, TreeNode } from "../../ipc/bindings";
import { expandKey } from "./collectionsStore";
import type { TreeRowModel } from "./treeRows";

const folderKeys = (id: string, nodes: readonly TreeNode[]): readonly string[] =>
  nodes.flatMap((node) => (node.kind === "folder" ? [expandKey(id, node.path), ...folderKeys(id, node.children)] : []));

/** The expansion set that shows every row, for searching through closed folders. */
export const allRowKeys = (trees: readonly CollectionTree[]): ReadonlySet<string> =>
  new Set(trees.flatMap((t) => [expandKey(t.collection.id, ""), ...folderKeys(t.collection.id, t.children)]));

/**
 * Rows whose name matches, with what contains them and what they contain.
 * `rows` must be depth-first; rows keep their sibling positions, so moving them stays correct.
 */
export function filterRows(rows: readonly TreeRowModel[], query: string): readonly TreeRowModel[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return rows;
  const keep = new Set<string>();
  const path: TreeRowModel[] = [];
  for (const row of rows) {
    path.length = row.level - 1;
    path.push(row);
    if (!path.some((r) => r.name.toLowerCase().includes(needle))) continue;
    for (const r of path) keep.add(r.key);
  }
  return rows.filter((r) => keep.has(r.key));
}
