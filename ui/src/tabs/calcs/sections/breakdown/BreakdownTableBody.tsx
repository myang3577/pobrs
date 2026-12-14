// Inline handlers are idiomatic React; memoizing each cell adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BreakdownCellTooltip,
  BreakdownCellView,
  BreakdownColumnView,
  BreakdownTableView,
} from "../../../../backend/types/calcs";
import type { BuildView, TreeGraphView } from "../../../../backend/types";
import { BreakdownCellTooltipPopup } from "./BreakdownCellTooltipPopup";
import type { JSX } from "react";
import { TextSpans } from "./TextSpans";
import { spanText } from "./span-text";
import { useState } from "react";
import { withKeys } from "../../../../shared/with-keys";

interface BreakdownTableBodyProps {
  readonly table: BreakdownTableView;
  readonly build?: BuildView | undefined;
  readonly tree?: TreeGraphView | undefined;
}

interface HoveredCellTooltip {
  readonly tooltip: BreakdownCellTooltip;
  readonly rect: DOMRect;
}

const EMPTY_COUNT = 0;
const STEP_ONE = 1;

/** Matches upstream `CalcBreakdownControl.lua:611-615` numeric right-alignment heuristic. */
function isNumericCellText(text: string): boolean {
  if (text === "") {
    return false;
  }
  const hasLetters = /[A-Za-z]/u.test(text);
  const hasRange = text.includes(" to ");
  const hasParens = /\([^)]*\)/u.test(text);
  return !hasLetters || hasRange || hasParens;
}

function rowKeyText(row: readonly BreakdownCellView[]): string {
  return row.map((cell) => spanText(cell.spans)).join("|");
}

function keptColumnIndexes(table: BreakdownTableView): readonly number[] {
  const indexes: number[] = [];
  for (let colIdx = EMPTY_COUNT; colIdx < table.columns.length; colIdx += STEP_ONE) {
    const populated = table.rows.some((row) => {
      const cell = row[colIdx];
      return cell !== undefined && cell.spans.length > EMPTY_COUNT;
    });
    if (populated) {
      indexes.push(colIdx);
    }
  }
  return indexes;
}

function alignAttrOf(
  col: BreakdownColumnView | undefined,
  cell: BreakdownCellView | undefined,
): "right" | undefined {
  if (col?.right === true && cell !== undefined && isNumericCellText(spanText(cell.spans))) {
    return "right";
  }
  return undefined;
}

interface DataCellSpec {
  readonly key: string;
  readonly col: BreakdownColumnView | undefined;
  readonly cell: BreakdownCellView | undefined;
  readonly onHover: (hovered?: HoveredCellTooltip) => void;
}

function interactiveAttrOf(tooltip: BreakdownCellTooltip | undefined): "true" | undefined {
  if (tooltip !== undefined) {
    return "true";
  }
  return undefined;
}

function renderDataCell({ key, col, cell, onHover }: DataCellSpec): JSX.Element {
  const cellTooltip = cell?.tooltip;
  return (
    <td
      key={key}
      data-align={alignAttrOf(col, cell)}
      data-interactive={interactiveAttrOf(cellTooltip)}
      onMouseEnter={(event) => {
        if (cellTooltip !== undefined) {
          onHover({ rect: event.currentTarget.getBoundingClientRect(), tooltip: cellTooltip });
        }
      }}
      onMouseLeave={() => {
        if (cellTooltip !== undefined) {
          onHover();
        }
      }}
    >
      {cell !== undefined && <TextSpans spans={cell.spans} />}
    </td>
  );
}

/**
 * A table of a breakdown (`CalcBreakdownControl:DrawBreakdownTable`):
 * - Omits columns where no row supplies text.
 * - Uses content-based column widths.
 * - Honors right alignment on flagged numeric columns.
 * - Shows source total, item card, or passive tree preview on cell hover.
 */
function BreakdownTableBody({
  table,
  build,
  tree,
}: BreakdownTableBodyProps): JSX.Element | undefined {
  const [hovered, setHovered] = useState<HoveredCellTooltip>();
  const keptIndexes = keptColumnIndexes(table);
  if (keptIndexes.length === EMPTY_COUNT) {
    return undefined;
  }
  const columns = keptIndexes
    .map((idx) => table.columns[idx])
    .filter((col): col is BreakdownColumnView => col !== undefined);

  return (
    <div className="breakdown-group">
      {table.label !== null && <h4>{table.label}:</h4>}
      <table className="breakdown-table breakdown-table-fit">
        <thead>
          <tr>
            {withKeys(columns, (col) => col.label).map(({ item, key }) => (
              <th key={key} scope="col">
                {item.label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {withKeys(table.rows, rowKeyText).map(({ item: row, key }) => (
            <tr key={key}>
              {keptIndexes.map((colIdx, displayIdx) =>
                renderDataCell({
                  cell: row[colIdx],
                  col: columns[displayIdx],
                  key: columns[displayIdx]?.label ?? String(colIdx),
                  onHover: setHovered,
                }),
              )}
            </tr>
          ))}
        </tbody>
      </table>
      {table.footer !== null && <p className="muted breakdown-footer">{table.footer}</p>}
      {hovered !== undefined && (
        <BreakdownCellTooltipPopup
          tooltip={hovered.tooltip}
          anchorRect={hovered.rect}
          build={build}
          tree={tree}
        />
      )}
    </div>
  );
}

export { BreakdownTableBody };
