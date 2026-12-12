// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { StatDelta } from "../backend/types";
import { withKeys } from "../shared/with-keys";

function deltaClassName(improved: boolean, itemClassName: string | undefined): string {
  let signClass = "diff-neg";
  if (improved) {
    signClass = "diff-pos";
  }
  if (itemClassName === undefined || itemClassName === "") {
    return signClass;
  }
  return `${itemClassName} ${signClass}`;
}

interface StatDeltaListProps {
  readonly deltas: readonly StatDelta[];
  /** Render items inside a `<ul>` (`"list"`) or plain `<div>` rows (`"rows"`). */
  readonly variant?: "list" | "rows" | undefined;
  readonly listClassName?: string | undefined;
  readonly itemClassName?: string | undefined;
}

/** Shared stat-delta list for passive tree tooltips and item diff previews. */
function StatDeltaList({
  deltas,
  variant = "rows",
  listClassName,
  itemClassName,
}: StatDeltaListProps): JSX.Element {
  const rows = withKeys(deltas, (entry) => entry.stat).map(({ item, key }) => ({
    className: deltaClassName(item.improved, itemClassName),
    key,
    line: item.line,
  }));
  if (variant === "list") {
    return (
      <ul className={listClassName}>
        {rows.map(({ className, key, line }) => (
          <li key={key} className={className}>
            {line}
          </li>
        ))}
      </ul>
    );
  }
  return (
    <>
      {rows.map(({ className, key, line }) => (
        <div key={key} className={className}>
          {line}
        </div>
      ))}
    </>
  );
}

export { StatDeltaList };
