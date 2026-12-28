import type { DragEvent } from "react";
import { Icon } from "../../ui/icons";
import { Menu } from "../../ui/Menu";
import { MethodBadge } from "../../ui/MethodBadge";
import { menuItemsFor, type RowActions } from "./rowMenu";
import { kindBadge } from "./requestKind";
import type { TreeRowModel } from "./treeRows";

export interface TreeRowProps {
  readonly row: TreeRowModel;
  readonly focused: boolean;
  /** The request open in the active tab. */
  readonly selected?: boolean;
  readonly actions: RowActions;
  readonly onActivate: (row: TreeRowModel) => void;
  readonly onFocusRow: (row: TreeRowModel) => void;
  readonly onDragStart: (row: TreeRowModel, event: DragEvent) => void;
  readonly onDragOver: (row: TreeRowModel, event: DragEvent) => void;
  readonly onDrop: (row: TreeRowModel, event: DragEvent) => void;
}

const ADD_ONLY_HINT = "Add-only: AI assistants can add here but cannot change or remove anything.";

/** Requests lead with their method, everything else with a chevron and a folder. */
function RowLead({ row }: { readonly row: TreeRowModel }) {
  if (row.kind !== "request")
    return (
      <>
        <span className={row.expanded ? "tree-chevron chevron chevron-open" : "tree-chevron chevron"}>
          {row.expanded === undefined ? null : <Icon name="chevron-right" />}
        </span>
        <Icon name={row.expanded ? "folder-open" : "folder"} />
      </>
    );
  return <MethodBadge method={kindBadge(row.requestKind, row.method) ?? ""} />;
}

export function TreeRow({
  row,
  focused,
  selected,
  actions,
  onActivate,
  onFocusRow,
  onDragStart,
  onDragOver,
  onDrop,
}: TreeRowProps) {
  const draggable = row.kind === "folder" || row.kind === "request";
  const classes = ["tree-row", `tree-${row.kind}`, !row.available ? "tree-missing" : ""]
    .filter(Boolean)
    .join(" ");
  const label = row.available ? row.name : `${row.name} (missing)`;
  return (
    <div
      role="treeitem"
      aria-level={row.level}
      aria-expanded={row.expanded}
      aria-selected={selected || undefined}
      aria-label={label}
      aria-description={row.addOnly ? ADD_ONLY_HINT : undefined}
      data-row-key={row.key}
      tabIndex={focused ? 0 : -1}
      className={classes}
      style={{ paddingLeft: 6 + (row.level - 1) * 18 }}
      draggable={draggable}
      onClick={() => onActivate(row)}
      onFocus={() => onFocusRow(row)}
      onDragStart={(event) => onDragStart(row, event)}
      onDragOver={(event) => onDragOver(row, event)}
      onDrop={(event) => onDrop(row, event)}
    >
      <RowLead row={row} />
      <span className="tree-label">{label}</span>
      {row.addOnly ? <span className="tree-tag" title={ADD_ONLY_HINT}>Add-only</span> : null}
      {row.kind === "collection" || row.kind === "folder" ? <span className="tree-count" aria-hidden="true">{row.childCount}</span> : null}
      {/* The menu must not trigger row activation or tree key handling. */}
      <span
        className="tree-menu-slot"
        role="none"
        onClick={(event) => event.stopPropagation()}
        onKeyDown={(event) => event.stopPropagation()}
      >
        <Menu
          label={`Actions for ${row.name}`}
          icon="chevron-down"
          className="tree-menu"
          items={menuItemsFor(row, actions)}
        />
      </span>
    </div>
  );
}
