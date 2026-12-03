// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { SortKey, SortState } from "./calc-rows";
import { calcRows, changedRows, visibleCalcRows } from "./calc-rows";
import type { BaselineStats } from "../../stats/stat-delta";
import type { BuildView } from "../../backend/types";
import { DeltaBadge } from "../../stats/DeltaBadge";
import type { JSX } from "react";
import { SortHeader } from "./SortHeader";
import { useState } from "react";

const COLUMNS: readonly { key: SortKey; label: string }[] = [
  { key: "name", label: "Name" },
  { key: "type", label: "Type" },
  { key: "value", label: "Value" },
];

/** Searchable, sortable table of every calculated stat, flag, and string. */
function StatInspector({
  build,
  baseline,
}: {
  readonly build: BuildView | undefined;
  readonly baseline?: BaselineStats | undefined;
}): JSX.Element {
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<SortState>({ descending: false, key: "name" });
  const [changedOnly, setChangedOnly] = useState(false);
  const comparing = baseline !== undefined;
  const filtering = comparing && changedOnly;
  let source = calcRows(build, baseline, filtering);
  if (filtering) {
    source = changedRows(source);
  }
  const rows = visibleCalcRows(source, query, sort);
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
      {comparing && (
        <label className="check">
          <input
            type="checkbox"
            checked={changedOnly}
            onChange={(event) => {
              setChangedOnly(event.target.checked);
            }}
          />
          <span>Changed only</span>
        </label>
      )}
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
            {comparing && <th scope="col">Change</th>}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={`${row.type}:${row.name}`}>
              <td>{row.name}</td>
              <td>{row.type}</td>
              <td>{row.value}</td>
              {comparing && <td>{row.delta !== undefined && <DeltaBadge delta={row.delta} />}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

export { StatInspector };
