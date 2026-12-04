import { useId, type ReactNode } from "react";
import { Icon, type IconName } from "./icons";

export interface TreeGroupProps {
  readonly label: string;
  readonly icon?: IconName;
  readonly count?: number;
  readonly open: boolean;
  readonly onToggle: () => void;
  readonly children: ReactNode;
}

/** Collapsible group with a heading button. */
export function TreeGroup({ label, icon, count, open, onToggle, children }: TreeGroupProps) {
  const uid = useId();
  const labelId = `${uid}-label`;
  return (
    <section className="tree-group">
      <h3>
        <button type="button" aria-expanded={open} onClick={onToggle}>
          <span className={open ? "chevron chevron-open" : "chevron"}>
            <Icon name="chevron-right" />
          </span>
          {icon ? <Icon name={icon} /> : null}
          <span id={labelId} className="tree-group-label">{label}</span>
          {count === undefined ? null : <span className="tree-group-count">{count}</span>}
        </button>
      </h3>
      {open ? (
        <div role="region" aria-labelledby={labelId} className="tree-group-body">
          {children}
        </div>
      ) : null}
    </section>
  );
}
