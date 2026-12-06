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

/** A message of the drawer and its ARIA role. */
interface ReportNotice {
  readonly text: string;
  readonly role: "alert" | "status" | undefined;
}

/** The message of a drawer without rows, or `undefined` when it has rows. */
function reportNotice(report: PowerReportState, hasRows: boolean): ReportNotice | undefined {
  const { stat, loading, error, result } = report;
  if (stat === undefined) {
    return { role: undefined, text: "Select a power stat to rank the candidates." };
  }
  if (loading) {
    return { role: "status", text: "Ranking candidates…" };
  }
  if (error !== "") {
    return { role: "alert", text: `Power report failed: ${error}` };
  }
  if (result !== undefined && !hasRows) {
    return { role: undefined, text: "No reachable candidate raises this stat." };
  }
  return undefined;
}

/** Drawer that ranks the candidates of the power heatmap. A row click centers its node. */
function PowerReportPanel({ report }: { readonly report: PowerReportState }): JSX.Element {
  const [sort, setSort] = useState<PowerReportSort>("per_point");
  const { result, nodeById, focusedId, onClose, stat } = report;
  const rows = useMemo(() => powerReportRows(result, nodeById, sort), [result, nodeById, sort]);
  const notice = reportNotice(report, rows.length > 0);
  return (
    <aside className="power-report" aria-label="Power report">
      <header>
        <strong>Power Report</strong>
        {stat !== undefined && <span className="muted">{POWER_STAT_LABELS[stat]}</span>}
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
      {notice !== undefined && (
        <p className="muted" role={notice.role}>
          {notice.text}
        </p>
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
