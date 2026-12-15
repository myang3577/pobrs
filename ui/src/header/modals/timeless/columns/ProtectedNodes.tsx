// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { TimelessNodeOption } from "../../../../backend/types/timeless";

function toggled(list: readonly number[], id: number, checked: boolean): readonly number[] {
  if (checked) {
    return [...list, id];
  }
  return list.filter((each) => each !== id);
}

/**
 * `Protect allocated nodes from changing:`: the allocated passives that Militant Faith or
 * Reclaimed Malevolence must not change, sorted by name as upstream sorts them.
 */
function ProtectedNodes({
  nodes,
  protectedNodes,
  onChange,
}: {
  readonly nodes: readonly TimelessNodeOption[];
  readonly protectedNodes: readonly number[];
  readonly onChange: (protectedNodes: readonly number[]) => void;
}): JSX.Element {
  return (
    <fieldset className="timeless-column-group">
      <legend>Protect allocated nodes from changing:</legend>
      {nodes
        .toSorted((first, second) => first.name.localeCompare(second.name))
        .map((node) => (
          <label key={node.node_id} className="check">
            <input
              type="checkbox"
              checked={protectedNodes.includes(node.node_id)}
              onChange={(event) => {
                onChange(toggled(protectedNodes, node.node_id, event.currentTarget.checked));
              }}
            />
            {node.name}
          </label>
        ))}
    </fieldset>
  );
}

export { ProtectedNodes };
