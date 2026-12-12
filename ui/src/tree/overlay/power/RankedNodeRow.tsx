// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { PowerReportRow, PowerReportState } from "./power-report";
import { powerTone, rowPointsText } from "./power-report";
import type { JSX } from "react";

type RowActions = Pick<PowerReportState, "onHover" | "onHoverEnd" | "onSelect">;

interface RankedNodeRowProps {
  readonly row: PowerReportRow;
  readonly lowerIsBetter: boolean;
  readonly focused: boolean;
  readonly report: RowActions;
}

/** The hover handlers of a row: a hover previews the path of its node. */
function hoverHandlers(row: PowerReportRow, report: RowActions): JSX.IntrinsicElements["tr"] {
  const { node } = row;
  if (node === undefined) {
    return {};
  }
  const { onHover, onHoverEnd } = report;
  const { id } = node;
  function preview(): void {
    onHover(id);
  }
  return { onBlur: onHoverEnd, onFocus: preview, onMouseEnter: preview, onMouseLeave: onHoverEnd };
}

/** The name cell content of a row. A click centers its node. */
function nameContent(row: PowerReportRow, report: RowActions): JSX.Element {
  const { node } = row;
  const title = row.stats.join("\n");
  if (node === undefined) {
    return <span title={title}>{row.name}</span>;
  }
  return (
    <button
      type="button"
      className="power-report-node"
      title={title}
      onClick={() => {
        report.onSelect(node);
      }}
    >
      {row.name}
    </button>
  );
}

/**
 * One row of the power report. A hover previews its path and a click centers its node. A cluster
 * notable is not on the tree, so its row does neither.
 */
function RankedNodeRow({ row, lowerIsBetter, focused, report }: RankedNodeRowProps): JSX.Element {
  const { entry } = row;
  return (
    <tr aria-current={focused} {...hoverHandlers(row, report)}>
      <td>{row.type}</td>
      <td className="power-report-name">{nameContent(row, report)}</td>
      <td className={`power-${powerTone(entry.power, lowerIsBetter)}`}>{entry.power_text}</td>
      <td>{rowPointsText(row)}</td>
      <td className={`power-${powerTone(entry.per_point, lowerIsBetter)}`}>
        {entry.per_point_text}
      </td>
    </tr>
  );
}

export { RankedNodeRow };
