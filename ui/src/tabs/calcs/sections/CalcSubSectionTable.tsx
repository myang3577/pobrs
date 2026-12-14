// Inline handlers and fixed upstream label gutter geometry read clearer inline.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcCellView, CalcRowView, CalcSubSectionView } from "../../../backend/types";
import type { CellInteraction } from "./cell-interaction";
import type { JSX } from "react";
import { TextSpans } from "./breakdown/TextSpans";
import { cardSearchAttr } from "./lua-pattern";
import { withKeys } from "../../../shared/with-keys";

interface CalcSubSectionTableProps {
  readonly sub: CalcSubSectionView;
  readonly colWidth: number;
  readonly selection: CellInteraction;
  readonly search: string;
  readonly isOverlay: boolean;
}

interface RowRenderContext {
  readonly selection: CellInteraction;
  readonly search: string;
  readonly isOverlay: boolean;
}

const LABEL_GUTTER_PX = 134;
const LABEL_COL_STYLE: React.CSSProperties = { width: `${LABEL_GUTTER_PX}px` };
const COL_WIDTH_STYLES = new Map<number, React.CSSProperties>();

function colWidthStyle(colWidth: number): React.CSSProperties {
  const cached = COL_WIDTH_STYLES.get(colWidth);
  if (cached !== undefined) {
    return cached;
  }
  const created: React.CSSProperties = { width: `${colWidth}px` };
  COL_WIDTH_STYLES.set(colWidth, created);
  return created;
}

function cellName(cell: CalcCellView): string {
  return cell.text.map((span) => span.text).join("");
}

function activeAttr(active: boolean): "true" | undefined {
  if (active) {
    return "true";
  }
  return undefined;
}

function renderCell(cell: CalcCellView, label: string, selection: CellInteraction): JSX.Element {
  const { id } = cell;
  if (id === null) {
    return <TextSpans spans={cell.text} />;
  }
  return (
    <button
      type="button"
      className="stat-select-btn"
      aria-label={`${label}: ${cellName(cell)}`}
      aria-pressed={selection.pinnedCell === id}
      onMouseEnter={(event) => {
        selection.onHoverCell(id, event.currentTarget);
      }}
      onMouseLeave={() => {
        selection.onHoverCell();
      }}
      onClick={(event) => {
        selection.onClickCell(id, event.currentTarget);
      }}
    >
      <TextSpans spans={cell.text} />
    </button>
  );
}

/** A row without a label has the headers of the columns. */
function renderHeaderRow(row: CalcRowView): JSX.Element {
  return (
    <>
      <th scope="col">
        <span className="visually-hidden">Stat</span>
      </th>
      {withKeys(row.cells, cellName).map(({ item, key }) => (
        <th key={key} scope="col">
          <TextSpans spans={item.text} />
        </th>
      ))}
    </>
  );
}

function renderRow(row: CalcRowView, context: RowRenderContext): JSX.Element {
  const { label } = row;
  if (label === null) {
    return renderHeaderRow(row);
  }
  const { isOverlay, search, selection } = context;
  return (
    <>
      <th
        scope="row"
        data-tone={row.color?.toLowerCase()}
        data-search-match={cardSearchAttr(label, search, isOverlay)}
      >
        {label}:
      </th>
      {withKeys(row.cells, cellName).map(({ item, key }) => {
        const active =
          item.id !== null &&
          (selection.pinnedCell === item.id ||
            (selection.pinnedCell === undefined && selection.hoveredCell === item.id));
        return (
          <td key={key} data-active={activeAttr(active)}>
            {renderCell(item, label, selection)}
          </td>
        );
      })}
    </>
  );
}

function valueColumnCount(sub: CalcSubSectionView): number {
  let maxCols = 1;
  for (const row of sub.rows) {
    maxCols = Math.max(maxCols, row.cells.length);
  }
  return maxCols;
}

/** Data table rendered inside an expanded Calcs subsection. */
function CalcSubSectionTable({
  sub,
  colWidth,
  selection,
  search,
  isOverlay,
}: CalcSubSectionTableProps): JSX.Element {
  const colCount = valueColumnCount(sub);
  const colKeys = Array.from({ length: colCount }, (_unused, idx) => `col-${idx}`);
  const colStyle = colWidthStyle(colWidth);
  const context: RowRenderContext = { isOverlay, search, selection };
  return (
    <table className="calc-table">
      <colgroup>
        <col style={LABEL_COL_STYLE} />
        {colKeys.map((colKey) => (
          <col key={colKey} style={colStyle} />
        ))}
      </colgroup>
      <tbody>
        {withKeys(sub.rows, (row) => row.label ?? "").map(({ item, key }) => (
          <tr key={key}>{renderRow(item, context)}</tr>
        ))}
      </tbody>
    </table>
  );
}

export { CalcSubSectionTable };
