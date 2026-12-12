// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FinderOptions } from "./TimelessFinderOptions";
import type { JSX } from "react";
import type { TimelessNodeOption } from "../../../backend/types/timeless";

/** Militant Faith. */
const MILITANT_FAITH = 4;
/** Reclaimed Malevolence. */
const RECLAIMED_MALEVOLENCE = 11;
/** Jewel types that protect allocated passives from a change. */
const PROTECTING_TYPES: ReadonlySet<number> = new Set([MILITANT_FAITH, RECLAIMED_MALEVOLENCE]);
/** Node distances of the slider (`socketFilterAdditionalDistanceMAX`). */
const MIN_NODE_DISTANCE = 0;
const MAX_NODE_DISTANCE = 10;
const NO_NODES = 0;

function toggled(list: readonly number[], id: number, checked: boolean): readonly number[] {
  if (checked) {
    return [...list, id];
  }
  return list.filter((each) => each !== id);
}

/**
 * The options of `Filter Nodes`: the node distance of the unallocated passives, and the allocated
 * passives that Militant Faith or Reclaimed Malevolence must not change.
 */
function TimelessNodeFilter({
  protectable,
  options,
  onChange,
}: {
  readonly protectable: readonly TimelessNodeOption[];
  readonly options: FinderOptions;
  readonly onChange: (patch: Partial<FinderOptions>) => void;
}): JSX.Element {
  return (
    <div className="timeless-node-filter">
      <label>
        Node Distance:
        <input
          aria-label="Node Distance"
          type="range"
          min={MIN_NODE_DISTANCE}
          max={MAX_NODE_DISTANCE}
          value={options.nodeDistance}
          onChange={(event) => {
            onChange({ nodeDistance: Number(event.currentTarget.value) });
          }}
        />
        {options.nodeDistance}
      </label>
      {protectable.length > NO_NODES && (
        <fieldset>
          <legend>Protect allocated nodes from changing:</legend>
          {protectable.map((node) => (
            <label key={node.node_id}>
              <input
                type="checkbox"
                checked={options.protectedNodes.includes(node.node_id)}
                onChange={(event) => {
                  onChange({
                    protectedNodes: toggled(
                      options.protectedNodes,
                      node.node_id,
                      event.currentTarget.checked,
                    ),
                  });
                }}
              />
              {node.name}
            </label>
          ))}
        </fieldset>
      )}
    </div>
  );
}

export { PROTECTING_TYPES, RECLAIMED_MALEVOLENCE, TimelessNodeFilter };
