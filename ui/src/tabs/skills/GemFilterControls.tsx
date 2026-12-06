// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { COLOR_FILTERS, KIND_FILTERS, filterLabel } from "./gem-filters";
import type { GemFilter } from "./gem-filters";
import type { JSX } from "react";

interface GemFilterControlsProps {
  readonly groupTitle: string;
  readonly filter: GemFilter;
  /** Whether the list shows ranked supports. The kind is then fixed to supports. */
  readonly rankingSupports: boolean;
  readonly onChange: (filter: GemFilter) => void;
}

/** The kind that the list shows. Ranked supports are always supports. */
function shownKind(filter: GemFilter, rankingSupports: boolean): GemFilter["kind"] {
  if (rankingSupports) {
    return "support";
  }
  return filter.kind;
}

/** Search box, kind list, and color list of the gem browser. */
function GemFilterControls({
  groupTitle,
  filter,
  rankingSupports,
  onChange,
}: GemFilterControlsProps): JSX.Element {
  return (
    <div className="form-row">
      <input
        type="search"
        aria-label={`Search gems for ${groupTitle}`}
        placeholder="Search gem name or tag..."
        value={filter.query}
        onChange={(event) => {
          onChange({ ...filter, query: event.target.value });
        }}
      />
      <select
        aria-label={`Gem kind for ${groupTitle}`}
        value={shownKind(filter, rankingSupports)}
        disabled={rankingSupports}
        onChange={(event) => {
          const kind = KIND_FILTERS.find((entry) => entry === event.target.value);
          onChange({ ...filter, kind: kind ?? "all" });
        }}
      >
        {KIND_FILTERS.map((entry) => (
          <option key={entry} value={entry}>
            {filterLabel(entry)}
          </option>
        ))}
      </select>
      <select
        aria-label={`Gem color for ${groupTitle}`}
        value={filter.color}
        onChange={(event) => {
          const color = COLOR_FILTERS.find((entry) => entry === event.target.value);
          onChange({ ...filter, color: color ?? "all" });
        }}
      >
        {COLOR_FILTERS.map((entry) => (
          <option key={entry} value={entry}>
            {filterLabel(entry)}
          </option>
        ))}
      </select>
    </div>
  );
}

export { GemFilterControls };
