// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { PowerReportFilter, PowerReportView } from "./power-report";
import type { JSX } from "react";

/** The choices of the report filter (`filterSelect`). */
const FILTERS: readonly { readonly value: PowerReportFilter; readonly label: string }[] = [
  { label: "Show Unallocated", value: "unallocated" },
  { label: "Show Unallocated & Clusters", value: "unallocated_clusters" },
  { label: "Show Allocated", value: "allocated" },
];

/** "Show Masteries" and the filter of the report. A change sorts the rows by power. */
function ReportControls({
  view,
  onView,
}: {
  readonly view: PowerReportView;
  readonly onView: (view: PowerReportView) => void;
}): JSX.Element {
  return (
    <div className="power-report-controls">
      <label className="check">
        Show Masteries:
        <input
          type="checkbox"
          checked={view.showMasteries}
          onChange={(event) => {
            onView({ ...view, showMasteries: event.target.checked, sort: "power" });
          }}
        />
      </label>
      <select
        aria-label="Power report filter"
        value={view.filter}
        onChange={(event) => {
          const filter = FILTERS.find((each) => each.value === event.target.value)?.value;
          onView({ ...view, filter: filter ?? "unallocated", sort: "power" });
        }}
      >
        {FILTERS.map((each) => (
          <option key={each.value} value={each.value}>
            {each.label}
          </option>
        ))}
      </select>
    </div>
  );
}

export { ReportControls };
