// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

interface TreeToolbarProps {
  readonly query: string;
  readonly nodeCount: number;
  readonly allocatedCount: number;
  readonly matchCount: number;
  readonly onQuery: (query: string) => void;
  readonly onReset: () => void;
}

/** Node search, view reset, and tree counts. */
function TreeToolbar(props: TreeToolbarProps): JSX.Element {
  const { query, nodeCount, allocatedCount, matchCount, onQuery, onReset } = props;
  return (
    <div className="tree-toolbar">
      <label>
        Search nodes
        <input
          type="search"
          value={query}
          onChange={(event) => {
            onQuery(event.target.value);
          }}
        />
      </label>
      <button type="button" onClick={onReset}>
        Reset view
      </button>
      <span className="muted">
        {nodeCount} nodes · {allocatedCount} allocated
        {query.trim() !== "" && ` · ${matchCount} matches`}
      </span>
    </div>
  );
}

export { TreeToolbar };
