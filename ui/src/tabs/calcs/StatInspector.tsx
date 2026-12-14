// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { SortKey, SortState } from "./calc-rows";
import { calcRows, visibleCalcRows } from "./calc-rows";
import type { BuildView } from "../../backend/types";
import type { JSX } from "react";
import { SortHeader } from "./SortHeader";
import type { StatSelection } from "./use-stat-breakdown";
import { useState } from "react";

const COLUMNS: readonly { key: SortKey; label: string }[] = [
  { key: "name", label: "Name" },
  { key: "type", label: "Type" },
  { key: "value", label: "Value" },
];

interface StatInspectorProps {
  readonly build: BuildView | undefined;
  readonly selection?: StatSelection | undefined;
}

function flagAttr(active: boolean): "true" | undefined {
  if (active) {
    return "true";
  }
  return undefined;
}

function renderNameCell(
  name: string,
  selectable: boolean,
  selection: StatSelection | undefined,
): JSX.Element | string {
  if (!selectable || selection === undefined) {
    return name;
  }
  return (
    <button
      type="button"
      className="stat-select-btn"
      aria-pressed={selection.selectedStat === name}
      onClick={() => {
        selection.onSelectStat(name);
      }}
    >
      {name}
    </button>
  );
}

/** Searchable, sortable table of every calculated stat, flag, and string. */
function StatInspector({ build, selection }: StatInspectorProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<SortState>({ descending: false, key: "name" });
  const rows = visibleCalcRows(calcRows(build), query, sort);
  return (
    <section aria-label="All Calculated Stats" className="stat-inspector">
      <h3>All Calculated Stats</h3>
      <label>
        Search stats
        <input
          type="search"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
          }}
        />
      </label>
      <p className="muted">{rows.length} rows</p>
      <table>
        <thead>
          <tr>
            {COLUMNS.map(({ key, label }) => (
              <SortHeader
                key={key}
                label={label}
                column={key}
                sort={sort}
                onSort={(column) => {
                  setSort((prev) => ({
                    descending: prev.key === column && !prev.descending,
                    key: column,
                  }));
                }}
              />
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const selectable =
              row.type === "number" &&
              selection !== undefined &&
              selection.selectableStats.has(row.name);
            const selected = selectable && selection.selectedStat === row.name;
            return (
              <tr
                key={`${row.type}:${row.name}`}
                data-selectable={flagAttr(selectable)}
                data-selected={flagAttr(selected)}
              >
                <td>{renderNameCell(row.name, selectable, selection)}</td>
                <td>{row.type}</td>
                <td>{row.value}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}

export { StatInspector };
