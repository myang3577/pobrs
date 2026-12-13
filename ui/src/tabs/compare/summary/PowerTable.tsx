// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// An empty list has length 0, and a short ternary picks the color class of a change.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import { CATEGORY_LABELS, impactText, isBetter, perPointText, sortedRows } from "./power-rows";
import type { PowerColumn, PowerStatFormat } from "./power-rows";
import type { ComparePowerRow } from "../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

interface PowerTableProps {
  readonly rows: readonly ComparePowerRow[];
  /** Label of the stat, the header of the impact column. */
  readonly statLabel: string;
  readonly format: PowerStatFormat;
}

/** The header of each column. The impact column has the label of the stat. */
function columns(statLabel: string): readonly (readonly [PowerColumn | undefined, string])[] {
  return [
    ["category", "Category"],
    [undefined, "Name"],
    ["impact", statLabel],
    ["points", "Points"],
    ["per_point", "Per Point"],
  ];
}

/** The rows of the compare power report, sorted by the impact until a header click. */
function PowerTable({ rows, statLabel, format }: PowerTableProps): JSX.Element {
  const [column, setColumn] = useState<PowerColumn>("impact");
  const shown = sortedRows(
    rows.filter((row) => impactText(row, format) !== ""),
    column,
  );
  if (shown.length === 0) {
    return <p className="muted">No differences found.</p>;
  }
  return (
    <table className="compare-power" aria-label="Compare power report">
      <thead>
        <tr>
          {columns(statLabel).map(([key, label]) => (
            <th key={label} scope="col">
              {key === undefined && label}
              {key !== undefined && (
                <button
                  type="button"
                  aria-pressed={column === key}
                  onClick={() => {
                    setColumn(key);
                  }}
                >
                  {label}
                </button>
              )}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {shown.map((row) => (
          <tr key={`${row.category}:${row.name}`}>
            <td>{CATEGORY_LABELS[row.category]}</td>
            <td className={`item-card-${(row.rarity ?? "").toLowerCase()} compare-item-name`}>
              {row.name}
            </td>
            <td className={isBetter(row, format) ? "positive" : "negative"}>
              {impactText(row, format)}
            </td>
            <td>{row.points ?? ""}</td>
            <td>{perPointText(row, format)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export { PowerTable };
