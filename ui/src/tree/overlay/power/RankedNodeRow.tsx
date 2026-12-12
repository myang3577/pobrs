// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { PowerReportRow, PowerReportState } from "./power-report";
import { pointsText, powerTone } from "./power-report";
import type { JSX } from "react";

interface RankedNodeRowProps {
  readonly row: PowerReportRow;
  readonly lowerIsBetter: boolean;
  readonly focused: boolean;
  readonly report: Pick<PowerReportState, "onHover" | "onHoverEnd" | "onSelect">;
}

/** One row of the power report. A hover previews its path and a click centers its node. */
function RankedNodeRow({ row, lowerIsBetter, focused, report }: RankedNodeRowProps): JSX.Element {
  const { entry, node } = row;
  const { onHover, onHoverEnd, onSelect } = report;
  return (
    <tr
      aria-current={focused}
      onMouseEnter={() => {
        onHover(node.id);
      }}
      onMouseLeave={onHoverEnd}
      onFocus={() => {
        onHover(node.id);
      }}
      onBlur={onHoverEnd}
    >
      <td>{row.type}</td>
      <td className="power-report-name">
        <button
          type="button"
          className="power-report-node"
          title={node.stats.join("\n")}
          onClick={() => {
            onSelect(node);
          }}
        >
          {row.name}
        </button>
      </td>
      <td className={`power-${powerTone(entry.power, lowerIsBetter)}`}>{entry.power_text}</td>
      <td>{pointsText(entry)}</td>
      <td className={`power-${powerTone(entry.per_point, lowerIsBetter)}`}>
        {entry.per_point_text}
      </td>
    </tr>
  );
}

export { RankedNodeRow };
