// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { TreeSpecHandlers } from "../../overlay/tools/TreeSpecBar";
import type { TreeSpecRow } from "../../../backend/types/tree/specs";
import { specRowText } from "./spec-row";

interface SpecListProps {
  readonly specs: TreeSpecHandlers;
  /** The rows of the specs. `undefined` while they load; the list then shows the titles. */
  readonly rows: readonly TreeSpecRow[] | undefined;
  readonly selected: number;
  readonly onSelect: (specId: number) => void;
  readonly onHover: (specId: number) => void;
  readonly onLeave: () => void;
}

function rowLabel(
  rows: SpecListProps["rows"],
  spec: { readonly id: number; readonly title: string },
): string {
  const row = rows?.find((each) => each.id === spec.id);
  if (row === undefined) {
    return spec.title;
  }
  return specRowText(row);
}

function selectedClass(selected: boolean): string {
  if (selected) {
    return "spec-manager-row selected";
  }
  return "spec-manager-row";
}

/**
 * The specs in order, like upstream `PassiveSpecListControl`. A click selects one, and a double
 * click makes it the active spec.
 */
function SpecList(props: SpecListProps): JSX.Element {
  const { specs, rows, selected, onSelect, onHover, onLeave } = props;
  return (
    <div className="spec-manager-list" role="listbox" aria-label="Passive trees">
      {specs.sets.map((spec) => (
        <div
          key={spec.id}
          role="option"
          aria-selected={spec.id === selected}
          tabIndex={0}
          className={selectedClass(spec.id === selected)}
          onClick={() => {
            onSelect(spec.id);
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              void specs.handleSelect(spec.id);
            }
          }}
          onDoubleClick={() => {
            if (spec.id !== specs.active) {
              void specs.handleSelect(spec.id);
            }
          }}
          onMouseEnter={() => {
            onHover(spec.id);
          }}
          onMouseLeave={onLeave}
        >
          {rowLabel(rows, spec)}
          {spec.id === specs.active && <span className="muted"> (Current)</span>}
        </div>
      ))}
    </div>
  );
}

export { SpecList };
