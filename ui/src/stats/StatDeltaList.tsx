// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { JSX } from "react";
import type { StatDelta } from "../backend/types";
import { statLabel } from "./stat-label";

const PERCENT_SCALE = 100;
const ZERO = 0;

const DELTA_FORMAT = new Intl.NumberFormat("en-US", {
  maximumFractionDigits: 1,
  signDisplay: "exceptZero",
});

function formatDelta(entry: StatDelta): string {
  if (entry.stat === "MovementSpeedMod") {
    return `${DELTA_FORMAT.format(entry.delta * PERCENT_SCALE)}%`;
  }
  return DELTA_FORMAT.format(entry.delta);
}

function deltaClassName(delta: number, itemClassName: string | undefined): string {
  let signClass = "diff-neg";
  if (delta > ZERO) {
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

/** Shared stat-delta formatter and list for passive tree tooltips and item diff previews. */
function StatDeltaList({
  deltas,
  variant = "rows",
  listClassName,
  itemClassName,
}: StatDeltaListProps): JSX.Element {
  if (variant === "list") {
    return (
      <ul className={listClassName}>
        {deltas.map((entry) => (
          <li key={entry.stat} className={deltaClassName(entry.delta, itemClassName)}>
            {formatDelta(entry)} {statLabel(entry.stat)}
          </li>
        ))}
      </ul>
    );
  }
  return (
    <>
      {deltas.map((entry) => (
        <div key={entry.stat} className={deltaClassName(entry.delta, itemClassName)}>
          {formatDelta(entry)} {statLabel(entry.stat)}
        </div>
      ))}
    </>
  );
}

export { StatDeltaList };
