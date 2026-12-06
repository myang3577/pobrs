// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { PowerReportRow, PowerReportState } from "./power-report";
import { formatGain, formatSignedDelta } from "./power-report";
import type { JSX } from "react";
import type { TreeNodeKind } from "../../backend/types";

const KIND_BADGES: Partial<Readonly<Record<TreeNodeKind, string>>> = {
  keystone: "Keystone",
  notable: "Notable",
};

interface RankedNodeRowProps {
  readonly row: PowerReportRow;
  readonly focused: boolean;
  readonly report: Pick<PowerReportState, "onHover" | "onHoverEnd" | "onSelect">;
}

/** One candidate of the power report. A hover previews its path and a click centers it. */
function RankedNodeRow({ row, focused, report }: RankedNodeRowProps): JSX.Element {
  const badge = KIND_BADGES[row.node.kind];
  const { onHover, onHoverEnd, onSelect } = report;
  return (
    <tr
      aria-current={focused}
      onMouseEnter={() => {
        onHover(row.node.id);
      }}
      onMouseLeave={onHoverEnd}
      onFocus={() => {
        onHover(row.node.id);
      }}
      onBlur={onHoverEnd}
    >
      <td>
        <button
          type="button"
          className="power-report-node"
          onClick={() => {
            onSelect(row.node);
          }}
        >
          {row.node.name}
        </button>
        {badge !== undefined && (
          <span className={`badge power-kind-${row.node.kind}`}>{badge}</span>
        )}
      </td>
      <td>{row.points}</td>
      <td>{formatSignedDelta(row.delta)}</td>
      <td>{formatSignedDelta(row.perPoint)}</td>
      <td>{formatGain(row.relative)}</td>
    </tr>
  );
}

export { RankedNodeRow };
