// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { deltaDirection, formatRelativeDelta, formatSignedDelta } from "./format-rank";
import type { JSX } from "react";
import type { SupportRankEntry } from "../../../backend/types";

interface RankedSupportRowProps {
  readonly entry: SupportRankEntry;
  /** Adds the support to the group at the level and quality of its evaluation. */
  readonly onAdd: (entry: SupportRankEntry) => void;
}

/** One ranked support with its relative and absolute delta badges. A click adds it. */
function RankedSupportRow({ entry, onAdd }: RankedSupportRowProps): JSX.Element {
  const direction = deltaDirection(entry.delta);
  return (
    <li>
      <button
        type="button"
        onClick={() => {
          onAdd(entry);
        }}
      >
        <span className={`gem-dot gem-dot-${entry.color}`} aria-hidden="true" />
        {entry.name}{" "}
        <span className="muted">
          Lv {entry.level} Q {entry.quality}
        </span>{" "}
        <span className="badge stat-delta" data-direction={direction}>
          {formatRelativeDelta(entry.relative_delta)}
        </span>{" "}
        <span className="badge stat-delta" data-direction={direction}>
          {formatSignedDelta(entry.delta)}
        </span>
      </button>
    </li>
  );
}

export { RankedSupportRow };
