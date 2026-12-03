// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { SortKey, SortState } from "./calc-rows";
import { calcRows, visibleCalcRows } from "./calc-rows";
import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { SortHeader } from "./SortHeader";
import { WarningList } from "./WarningList";
import { useState } from "react";

const COLUMNS: readonly { key: SortKey; label: string }[] = [
  { key: "name", label: "Name" },
  { key: "type", label: "Type" },
  { key: "value", label: "Value" },
];

/** Searchable, sortable table of all calculation output, and the calculation warnings. */
function CalcsTab({ build }: { readonly build: BuildView | undefined }): JSX.Element {
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<SortState>({ descending: false, key: "name" });
  const rows = visibleCalcRows(calcRows(build), query, sort);
  return (
    <section aria-label="Calcs" className="tab-panel">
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
      <WarningList warnings={build?.warnings ?? []} />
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
          {rows.map((row) => (
            <tr key={`${row.type}:${row.name}`}>
              <td>{row.name}</td>
              <td>{row.type}</td>
              <td>{row.value}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

export { CalcsTab };
