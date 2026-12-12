// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CompareCalcRow } from "./calc-rows";
import type { JSX } from "react";
import { TextSpans } from "../../calcs/sections/TextSpans";

interface CompareCalcsTableProps {
  readonly rows: readonly CompareCalcRow[];
  readonly primaryLabel: string;
  readonly comparedLabel: string;
}

const NO_VALUE = "-";

function value(spans: CompareCalcRow["primary"]): JSX.Element {
  if (spans === undefined) {
    return <span className="muted">{NO_VALUE}</span>;
  }
  return <TextSpans spans={spans} />;
}

/** The rows of a part of a section, with the value of the active build, then the other. */
function CompareCalcsTable({
  rows,
  primaryLabel,
  comparedLabel,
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
              {row.label}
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
