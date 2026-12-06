// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POWER_STAT_LABELS, SORT_LABELS, powerReportRows } from "./power-report";
import type { PowerReportSort, PowerReportState } from "./power-report";
import { useMemo, useState } from "react";
import type { JSX } from "react";
import { RankedNodeRow } from "./RankedNodeRow";

const SORTS: readonly PowerReportSort[] = ["per_point", "total", "points"];

/** Drawer that ranks the candidates of the power heatmap. A row click centers its node. */
function PowerReportPanel({ report }: { readonly report: PowerReportState }): JSX.Element {
  const [sort, setSort] = useState<PowerReportSort>("per_point");
  const { result, nodeById, focusedId, onClose } = report;
  const rows = useMemo(() => powerReportRows(result, nodeById, sort), [result, nodeById, sort]);
  return (
    <aside className="power-report" aria-label="Power report">
      <header>
        <strong>Power Report</strong>
        {result !== undefined && <span className="muted">{POWER_STAT_LABELS[result.stat]}</span>}
        <label className="power-report-sort">
          Sort by
          <select
            value={sort}
            onChange={(event) => {
              setSort(SORTS.find((each) => each === event.target.value) ?? "per_point");
            }}
          >
            {SORTS.map((each) => (
              <option key={each} value={each}>
                {SORT_LABELS[each]}
              </option>
            ))}
          </select>
        </label>
        <button type="button" aria-label="Close power report" onClick={onClose}>
          ×
        </button>
      </header>
      {result === undefined && <p className="muted">Select a power stat to rank the candidates.</p>}
      {result !== undefined && rows.length === 0 && (
        <p className="muted">No reachable candidate raises this stat.</p>
      )}
      {rows.length > 0 && (
        <table>
          <thead>
            <tr>
              <th scope="col">Node</th>
              <th scope="col">Pts</th>
              <th scope="col">Delta</th>
              <th scope="col">Delta / Pt</th>
              <th scope="col">% Gain</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <RankedNodeRow
                key={row.node.id}
                row={row}
                focused={row.node.id === focusedId}
                report={report}
              />
            ))}
          </tbody>
        </table>
      )}
    </aside>
  );
}

export { PowerReportPanel };
