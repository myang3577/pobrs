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
  readonly onChange: (filter: GemFilter) => void;
}

const SEARCH_HINT =
  "Prefix tag searches with a colon and exclude tags with a dash, e.g. :fire:lightning:-cold:area";

/** Search box, kind list, color list, and legacy gem toggle of the gem browser. */
function GemFilterControls({ groupTitle, filter, onChange }: GemFilterControlsProps): JSX.Element {
  return (
    <div className="form-row">
      <input
        type="search"
        aria-label={`Search gems for ${groupTitle}`}
        placeholder="Search gem name or tag..."
        title={SEARCH_HINT}
        value={filter.query}
        onChange={(event) => {
          onChange({ ...filter, query: event.target.value });
        }}
      />
      <select
        aria-label={`Gem kind for ${groupTitle}`}
        value={filter.kind}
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
      <label className="check">
        <input
          type="checkbox"
          aria-label={`Show legacy gems for ${groupTitle}`}
          checked={filter.legacy}
          onChange={(event) => {
            onChange({ ...filter, legacy: event.target.checked });
          }}
        />
        Show legacy gems
      </label>
    </div>
  );
}

export { GemFilterControls };
