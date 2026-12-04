import "./request.css";
import type { EffectiveVariable } from "../../ipc/bindings";
import { KeyValueTable as Table, type KeyValueTableProps as TableProps } from "../../ui/KeyValueTable";
import { unresolvedAttrs } from "../environments/unresolvedAttrs";

export type { KeyValueRow } from "../../ui/KeyValueTable";

export interface KeyValueTableProps extends Omit<TableProps, "inputAttrs"> {
  readonly variables?: readonly EffectiveVariable[];
}

/** The shared table, flagging cells that name variables which do not resolve. */
export function KeyValueTable({ variables, ...props }: KeyValueTableProps) {
  return <Table {...props} inputAttrs={(text) => unresolvedAttrs(text, variables)} />;
}
