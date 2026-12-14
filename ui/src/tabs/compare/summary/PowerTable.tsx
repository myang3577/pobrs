// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// An empty list has length 0, column count is 5, and short ternaries pick the shown rows.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ComparePowerRow, TreeGraphView } from "../../../backend/types";
import type { CSSProperties, JSX } from "react";
import type { PowerColumn, PowerStatFormat } from "./power-rows";
import { impactText, sortedRows } from "./power-rows";
import { PowerRowTooltip } from "./PowerRowTooltip";
import { PowerTableRow } from "./PowerTableRow";
import { useState } from "react";

interface PowerTableProps {
  readonly status: "error" | "idle" | "loading" | "ready";
  readonly rows: readonly ComparePowerRow[];
  /** Label of the stat, the header of the impact column. */
  readonly statLabel: string;
  readonly format: PowerStatFormat;
  readonly column: PowerColumn;
  readonly onSort: (column: PowerColumn) => void;
  readonly compared: BuildView;
  readonly tree: TreeGraphView | undefined;
}

const COLUMN_COUNT = 5;

/** The row with a shown tooltip, and the place of the tooltip. */
interface HoveredRow {
  readonly row: ComparePowerRow;
  readonly position: CSSProperties;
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

function rowKey(row: ComparePowerRow): string {
  return `${row.category}:${row.node_id ?? row.item_id ?? ""}:${row.name}`;
}

function statusCell(status: PowerTableProps["status"]): JSX.Element | undefined {
  if (status === "idle") {
    return (
      <tr>
        <td colSpan={COLUMN_COUNT} className="muted">
          Select a metric above to generate the power report.
        </td>
      </tr>
    );
  }
  if (status === "loading") {
    return (
      <tr>
        <td colSpan={COLUMN_COUNT}>
          <span role="status">Calculating...</span>
        </td>
      </tr>
    );
  }
  if (status === "ready") {
    return (
      <tr>
        <td colSpan={COLUMN_COUNT} className="muted">
          No differences found.
        </td>
      </tr>
    );
  }
  return undefined;
}

/** The rows of the compare power report, sorted by the impact until a header click. */
function PowerTable({
  status,
  rows,
  statLabel,
  format,
  column,
  onSort,
  compared,
  tree,
}: PowerTableProps): JSX.Element {
  const [hovered, setHovered] = useState<HoveredRow>();
  const shown =
    status === "ready"
      ? sortedRows(
          rows.filter((row) => impactText(row, format) !== ""),
          column,
        )
      : [];
  const activeHover =
    hovered !== undefined && shown.some((row) => rowKey(row) === rowKey(hovered.row))
      ? hovered
      : undefined;
  return (
    <>
      <table className="compare-power" aria-label="Compare power report">
        <thead>
          <tr>
            {columns(statLabel).map(([key, label]) => (
              <th key={key ?? label} scope="col">
                {key === undefined && label}
                {key !== undefined && (
                  <button
                    type="button"
                    aria-pressed={column === key}
                    onClick={() => {
                      onSort(key);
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
          {shown.length === 0 && statusCell(status)}
          {shown.map((row) => (
            <PowerTableRow
              key={rowKey(row)}
              row={row}
              format={format}
              onHover={(position) => {
                setHovered({ position, row });
              }}
              onHoverEnd={() => {
                setHovered(undefined);
              }}
            />
          ))}
        </tbody>
      </table>
      {activeHover !== undefined && (
        <PowerRowTooltip
          row={activeHover.row}
          position={activeHover.position}
          compared={compared}
          tree={tree}
        />
      )}
    </>
  );
}

export { PowerTable };
