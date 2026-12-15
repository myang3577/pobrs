// One row of the Compare Power Report (`ComparePowerReportListControl`).

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// A short ternary picks the color class and the name cell.
/* oxlint-disable eslint/no-ternary */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CATEGORY_LABELS, impactText, isBetter, perPointText } from "./power-rows";
import type { CSSProperties, JSX, MouseEvent } from "react";
import type { ComparePowerRow } from "../../../backend/types";
import type { PowerStatFormat } from "./power-rows";
import { powerTooltipPosition } from "./power-tooltip-position";

function hasTooltip(row: ComparePowerRow): boolean {
  return (
    (row.category === "tree" && row.node_id !== null) ||
    (row.category === "item" && row.item_id !== null)
  );
}

interface PowerTableRowProps {
  readonly row: ComparePowerRow;
  readonly format: PowerStatFormat;
  /** Shows the tooltip of the row at a fixed position. */
  readonly onHover: (position: CSSProperties) => void;
  readonly onHoverEnd: () => void;
}

/** One row of the report. A `Tree` or `Item` row shows its tooltip on hover or focus. */
function PowerTableRow({ row, format, onHover, onHoverEnd }: PowerTableRowProps): JSX.Element {
  const interactive = hasTooltip(row);
  function hoverAt(event: MouseEvent): void {
    if (interactive) {
      onHover(powerTooltipPosition(event.clientX, event.clientY));
    }
  }
  return (
    <tr onMouseEnter={hoverAt} onMouseMove={hoverAt} onMouseLeave={onHoverEnd}>
      <td>{CATEGORY_LABELS[row.category]}</td>
      <td className={`item-card-${(row.rarity ?? "").toLowerCase()} compare-item-name`}>
        {interactive ? (
          <button
            type="button"
            className="hover-label"
            onFocus={(event) => {
              const name = event.currentTarget.getBoundingClientRect();
              onHover(powerTooltipPosition(name.right, name.bottom));
            }}
            onBlur={onHoverEnd}
          >
            {row.name}
          </button>
        ) : (
          row.name
        )}
      </td>
      <td className={isBetter(row, format) ? "positive" : "negative"}>{impactText(row, format)}</td>
      <td>{row.points ?? ""}</td>
      <td>{perPointText(row, format)}</td>
    </tr>
  );
}

export { PowerTableRow };
