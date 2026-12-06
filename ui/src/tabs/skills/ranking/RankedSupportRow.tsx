// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { deltaDirection, formatRelativeDelta, formatSignedDelta } from "./format-rank";
import type { JSX } from "react";
import type { SupportRankEntry } from "../../../backend/types";

interface RankedSupportRowProps {
  readonly entry: SupportRankEntry;
  /** Whether the relative badge shows. A baseline that is not positive has no relative change. */
  readonly showRelative: boolean;
  /** Whether an add is in progress. The row is disabled so a double click adds only once. */
  readonly adding: boolean;
  /** Adds the support to the group at the level and quality of its evaluation. */
  readonly onAdd: (entry: SupportRankEntry) => void;
}

/** One ranked support with its relative and absolute delta badges. A click adds it. */
function RankedSupportRow({
  entry,
  showRelative,
  adding,
  onAdd,
}: RankedSupportRowProps): JSX.Element {
  const direction = deltaDirection(entry.delta);
  return (
    <li>
      <button
        type="button"
        disabled={adding}
        onClick={() => {
          onAdd(entry);
        }}
      >
        <span className={`gem-dot gem-dot-${entry.color}`} aria-hidden="true" />
        {entry.name}{" "}
        <span className="muted">
          Lv {entry.level} Q {entry.quality}
        </span>{" "}
        {showRelative && (
          <>
            <span className="badge stat-delta" data-direction={direction}>
              {formatRelativeDelta(entry.relative_delta)}
            </span>{" "}
          </>
        )}
        <span className="badge stat-delta" data-direction={direction}>
          {formatSignedDelta(entry.delta)}
        </span>
      </button>
    </li>
  );
}

export { RankedSupportRow };
