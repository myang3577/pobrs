// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The row label is a small local component of the table.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CompareCalcRow } from "./calc-rows";
import type { JSX } from "react";
import { TextSpans } from "../../calcs/sections/breakdown/TextSpans";

interface CompareCalcsTableProps {
  readonly rows: readonly CompareCalcRow[];
  readonly primaryLabel: string;
  readonly comparedLabel: string;
  /** Shows the breakdown of a row. */
  readonly onHover: (row: CompareCalcRow) => void;
  readonly onHoverEnd: () => void;
}

const NO_VALUE = "-";

function value(spans: CompareCalcRow["primary"]): JSX.Element {
  if (spans === undefined) {
    return <span className="muted">{NO_VALUE}</span>;
  }
  return <TextSpans spans={spans} />;
}

/** The label of a row. Hover or focus on it shows the breakdown of the row (`DrawCalcsTooltip`). */
function RowLabel({
  row,
  onHover,
  onHoverEnd,
}: Pick<CompareCalcsTableProps, "onHover" | "onHoverEnd"> & {
  readonly row: CompareCalcRow;
}): JSX.Element {
  if (row.cellId === undefined) {
    return <span>{row.label}</span>;
  }
  function show(): void {
    onHover(row);
  }
  return (
    <button
      type="button"
      className="hover-label"
      onBlur={onHoverEnd}
      onFocus={show}
      onMouseEnter={show}
      onMouseLeave={onHoverEnd}
    >
      {row.label}
    </button>
  );
}

/** The rows of a part of a section, with the value of the active build, then the other. */
function CompareCalcsTable({
  rows,
  primaryLabel,
  comparedLabel,
  onHover,
  onHoverEnd,
}: CompareCalcsTableProps): JSX.Element {
  return (
    <table className="calc-table">
      <thead>
        <tr>
          <th scope="col">
            <span className="visually-hidden">Stat</span>
          </th>
          <th scope="col">{primaryLabel}</th>
          <th scope="col">{comparedLabel}</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.label}>
            <th scope="row" data-tone={row.color?.toLowerCase()}>
              <RowLabel row={row} onHover={onHover} onHoverEnd={onHoverEnd} />
            </th>
            <td>{value(row.primary)}</td>
            <td>{value(row.compared)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export { CompareCalcsTable };
