// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { PowerReportColumn, PowerReportView } from "./power-report";
import type { JSX } from "react";

/** `other` on the header of the column of the last sort: the order follows upstream. */
function sortState(view: PowerReportView, column: PowerReportColumn): "other" | undefined {
  if (view.sort === column) {
    return "other";
  }
  return undefined;
}

/** A column header that sorts the report by its column (`PowerReportListControl:ReSort`). */
function ReportSortHeader({
  column,
  label,
  view,
  onSort,
}: {
  readonly column: PowerReportColumn;
  readonly label: string;
  readonly view: PowerReportView;
  readonly onSort: (column: PowerReportColumn) => void;
}): JSX.Element {
  return (
    <th scope="col" aria-sort={sortState(view, column)}>
      <button
        type="button"
        className="power-report-sort"
        onClick={() => {
          onSort(column);
        }}
      >
        {label}
      </button>
    </th>
  );
}

export { ReportSortHeader };
