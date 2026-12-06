// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

interface ConfigSearchBoxProps {
  readonly query: string;
  /** Whether any config section or option matches the query. */
  readonly anyMatch: boolean;
  readonly onChange: (query: string) => void;
}

/** Case-insensitive search of the config options, with a Clear button and a no-match notice. */
function ConfigSearchBox({ query, anyMatch, onChange }: ConfigSearchBoxProps): JSX.Element {
  return (
    <div className="config-search">
      <div className="form-row">
        <input
          type="search"
          aria-label="Search config options"
          placeholder="Search config options"
          value={query}
          onChange={(event) => {
            onChange(event.target.value);
          }}
        />
        <button
          type="button"
          disabled={query === ""}
          onClick={() => {
            onChange("");
          }}
        >
          Clear
        </button>
      </div>
      {!anyMatch && (
        <p className="muted" role="status">
          {`No config options match "${query.trim()}".`}
        </p>
      )}
    </div>
  );
}

export { ConfigSearchBox };
