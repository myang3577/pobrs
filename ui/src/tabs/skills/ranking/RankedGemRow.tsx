// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { deltaDirection, formatRelativeDelta, formatSignedDelta } from "./format-rank";
import { GemIcon } from "../../../assets/ui-art/GemIcon";
import type { GemRankEntry } from "../../../backend/types";
import type { JSX } from "react";

interface RankedGemRowProps {
  readonly entry: GemRankEntry;
  /** Whether the relative badge shows. A baseline that is not positive has no relative change. */
  readonly showRelative: boolean;
  /** Whether an add is in progress. The row is disabled so a double click adds only once. */
  readonly adding: boolean;
  /** Adds the support to the group at the level and quality of its evaluation. */
  readonly onAdd: (entry: GemRankEntry) => void;
}

/** One ranked gem with its relative and absolute delta badges. A click adds it. */
function RankedGemRow({ entry, showRelative, adding, onAdd }: RankedGemRowProps): JSX.Element {
  const relativeText = formatRelativeDelta(entry.relative_delta);
  const deltaText = formatSignedDelta(entry.delta);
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
        <GemIcon nameSpec={entry.name} skillId={entry.skill_id} />
        {entry.name}{" "}
        <span className="muted">
          Lv {entry.level} Q {entry.quality}
        </span>{" "}
        {showRelative && (
          <>
            <span className="badge stat-delta" data-direction={deltaDirection(relativeText)}>
              {relativeText}
            </span>{" "}
          </>
        )}
        <span className="badge stat-delta" data-direction={deltaDirection(deltaText)}>
          {deltaText}
        </span>
      </button>
    </li>
  );
}

export { RankedGemRow };
