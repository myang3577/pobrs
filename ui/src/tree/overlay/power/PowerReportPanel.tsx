// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { PowerReportColumn, PowerReportState, PowerReportView } from "./power-report";
import { useCallback, useMemo, useState } from "react";
import type { JSX } from "react";
import { RankedNodeRow } from "./RankedNodeRow";
import { ReportControls } from "./ReportControls";
import { ReportSortHeader } from "./ReportSortHeader";
import { powerReportRows } from "./power-report";

/** A message of the drawer and its ARIA role. */
interface ReportNotice {
  readonly text: string;
  readonly role: "alert" | "status" | undefined;
}

/** The message above the rows (`PowerReportListControl.label`). */
function reportNotice(report: PowerReportState): ReportNotice {
  const { label, shown, loading, error, result } = report;
  if (!shown) {
    return { role: undefined, text: "Show Node Power to build the report." };
  }
  if (result?.request.metric.kind === "offence_defence") {
    return {
      role: undefined,
      text: `"${label}" not supported.  Select a specific stat from the dropdown.`,
    };
  }
  if (loading) {
    return { role: "status", text: "Building Power Report..." };
  }
  if (error !== "") {
    return { role: "alert", text: `Power report failed: ${error}` };
  }
  return { role: undefined, text: "Click to focus node on tree" };
}

const NO_ROWS = 0;

const INITIAL_VIEW: PowerReportView = {
  filter: "unallocated",
  showMasteries: true,
  sort: undefined,
};

/** Drawer that lists the power of the nodes. A row click centers its node. */
function PowerReportPanel({ report }: { readonly report: PowerReportState }): JSX.Element {
  const [view, setView] = useState(INITIAL_VIEW);
  const { result, nodeById, focusedId, onClose, label } = report;
  const rows = useMemo(() => powerReportRows(result, nodeById, view), [result, nodeById, view]);
  const notice = reportNotice(report);
  const onSort = useCallback((column: PowerReportColumn) => {
    setView((current) => ({ ...current, sort: column }));
  }, []);
  return (
    <aside className="power-report" aria-label="Power report">
      <header>
        <strong>Power Report</strong>
        <ReportControls view={view} onView={setView} />
        <button type="button" aria-label="Close power report" onClick={onClose}>
          ×
        </button>
      </header>
      <p className="muted" role={notice.role}>
        {notice.text}
      </p>
      {rows.length > NO_ROWS && (
        <table>
          <thead>
            <tr>
              <ReportSortHeader column="type" label="Type" view={view} onSort={onSort} />
              <th scope="col">Node Name</th>
              <ReportSortHeader column="power" label={label} view={view} onSort={onSort} />
              <ReportSortHeader column="points" label="Points" view={view} onSort={onSort} />
              <ReportSortHeader column="per_point" label="Per Point" view={view} onSort={onSort} />
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <RankedNodeRow
                key={row.key}
                row={row}
                lowerIsBetter={result?.lower_is_better ?? false}
                focused={row.node !== undefined && row.node.id === focusedId}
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
