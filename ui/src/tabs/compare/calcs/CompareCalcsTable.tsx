// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The row label is a small local component of the table.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CompareCalcRow } from "./calc-rows";
import type { JSX } from "react";
import { TextSpans } from "../../calcs/sections/breakdown/TextSpans";
import { sameRow } from "./breakdown/use-pinned-row";

/** The hover and the click of the rows whose breakdown shows (`DrawCalcsTooltip`). */
interface RowHover {
  readonly onHover: (row: CompareCalcRow) => void;
  readonly onHoverEnd: () => void;
  /** A click on a row. In PoE 2 it pins the breakdown of the row. */
  readonly onPin: (row: CompareCalcRow) => void;
}

interface CompareCalcsTableProps extends RowHover {
  readonly rows: readonly CompareCalcRow[];
  /** The pinned row, which has the border of PoE 2. */
  readonly pinned: CompareCalcRow | undefined;
}

const NO_VALUE = "-";

function value(spans: CompareCalcRow["primary"]): JSX.Element {
  if (spans === undefined) {
    return <span className="muted">{NO_VALUE}</span>;
  }
  return <TextSpans spans={spans} />;
}

/** The label of a row. Focus on it shows the breakdown of the row, and a click pins it. */
function RowLabel({
  row,
  onHover,
  onHoverEnd,
  onPin,
}: RowHover & { readonly row: CompareCalcRow }): JSX.Element {
  if (row.cellId === undefined) {
    return <span>{row.label}</span>;
  }
  return (
    <button
      type="button"
      className="hover-label"
      onBlur={onHoverEnd}
      onFocus={() => {
        onHover(row);
      }}
      onClick={(event) => {
        event.stopPropagation();
        onPin(row);
      }}
    >
      {row.label}
    </button>
  );
}

/**
 * The rows of a part of a section, with the value of the active build, then the other. A hover
 * anywhere on a row shows its breakdown, as upstream highlights the whole row.
 */
function CompareCalcsTable({
  rows,
  pinned,
  onHover,
  onHoverEnd,
  onPin,
}: CompareCalcsTableProps): JSX.Element {
  return (
    <table className="calc-table">
      <tbody>
        {rows.map((row) => (
          <tr
            key={row.label}
            data-pinned={sameRow(pinned, row)}
            onMouseEnter={() => {
              if (row.cellId !== undefined) {
                onHover(row);
              }
            }}
            onMouseLeave={onHoverEnd}
            onClick={(event) => {
              event.stopPropagation();
              onPin(row);
            }}
          >
            <th scope="row" data-tone={row.color?.toLowerCase()}>
              <RowLabel row={row} onHover={onHover} onHoverEnd={onHoverEnd} onPin={onPin} />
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
export type { RowHover };
