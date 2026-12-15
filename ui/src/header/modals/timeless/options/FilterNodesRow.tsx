// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { MAX_NODE_DISTANCE, MIN_NODE_DISTANCE } from "./finder-options";
import type { FinderOptions } from "./finder-options";
import { FinderRow } from "./FinderRow";
import type { JSX } from "react";
import { useId } from "react";

const NODE_DISTANCE_TITLE =
  "This controls the maximum amount of points that need to be spent to grab a node before its filtered out";

const FILTER_NODES_TITLE = [
  "Enable this option to exclude nodes that you do not have allocated on your active passive skill tree.",
  "This can be useful if you're never going to path towards those excluded nodes and don't care what happens to them.",
].join("\n");

/** `Filter Nodes:` and, when it is on, `Node Distance:` on the same row. */
function FilterNodesRow({
  options,
  onChange,
}: {
  readonly options: FinderOptions;
  readonly onChange: (patch: Partial<FinderOptions>) => void;
}): JSX.Element {
  const distanceId = useId();
  return (
    <FinderRow label="Filter Nodes:" title={FILTER_NODES_TITLE}>
      {(id) => (
        <>
          <input
            id={id}
            type="checkbox"
            checked={options.allocatedOnly}
            onChange={(event) => {
              onChange({ allocatedOnly: event.currentTarget.checked });
            }}
          />
          {options.allocatedOnly && (
            <>
              <label htmlFor={distanceId} title={NODE_DISTANCE_TITLE}>
                Node Distance:
              </label>
              <input
                id={distanceId}
                type="range"
                title={NODE_DISTANCE_TITLE}
                min={MIN_NODE_DISTANCE}
                max={MAX_NODE_DISTANCE}
                value={options.nodeDistance}
                onChange={(event) => {
                  onChange({ nodeDistance: Number(event.currentTarget.value) });
                }}
              />
              <span>{options.nodeDistance}</span>
            </>
          )}
        </>
      )}
    </FinderRow>
  );
}

export { FilterNodesRow };
