// Fixed viewport positioning offsets read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// BuildView and TreeGraphView are IPC objects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BreakdownCellTooltip, BuildView, TreeGraphView } from "../../../../backend/types";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { ItemCard } from "../../../items/card/ItemCard";
import type { JSX } from "react";
import { PassiveNodePreview } from "./PassiveNodePreview";
import { withKeys } from "../../../../shared/with-keys";

interface BreakdownCellTooltipPopupProps {
  readonly tooltip: BreakdownCellTooltip;
  readonly anchorRect: DOMRect;
  readonly build: BuildView | undefined;
  readonly tree: TreeGraphView | undefined;
}

const OFFSET_PX = 5;
const EDGE_MARGIN_PX = 4;
const EMPTY_NODES: readonly number[] = [];

function positiveOr(value: number | undefined, fallback: number): number {
  if (value !== undefined && value > 0) {
    return value;
  }
  return fallback;
}

function fallbackDimensions(kind: BreakdownCellTooltip["kind"]): readonly [number, number] {
  if (kind === "passive_node") {
    return [304, 304];
  }
  return [260, 120];
}

function clampTooltipPosition(
  anchorRect: DOMRect,
  el: HTMLDivElement | null,
  kind: BreakdownCellTooltip["kind"],
): { readonly left: number; readonly top: number } {
  const [fallbackW, fallbackH] = fallbackDimensions(kind);
  const width = positiveOr(el?.offsetWidth, fallbackW);
  const height = positiveOr(el?.offsetHeight, fallbackH);
  const vw = positiveOr(globalThis.innerWidth, 1280);
  const vh = positiveOr(globalThis.innerHeight, 800);
  let left = anchorRect.right + OFFSET_PX;
  if (left + width > vw - EDGE_MARGIN_PX) {
    left = Math.max(EDGE_MARGIN_PX, anchorRect.left - OFFSET_PX - width);
  }
  return {
    left,
    top: Math.max(EDGE_MARGIN_PX, Math.min(anchorRect.top, vh - height - EDGE_MARGIN_PX)),
  };
}

function renderLinesContent(lines: readonly string[]): JSX.Element {
  const [heading, ...rest] = lines;
  return (
    <>
      {heading !== undefined && <div className="breakdown-cell-tooltip-title">{heading}</div>}
      {withKeys(rest, (line: string) => line).map(({ item, key }) => (
        <div key={key} className="breakdown-cell-tooltip-line">
          {item}
        </div>
      ))}
    </>
  );
}

function tooltipClassName(kind: BreakdownCellTooltip["kind"]): string {
  if (kind === "item") {
    return "breakdown-cell-tooltip breakdown-cell-tooltip-item";
  }
  if (kind === "passive_node") {
    return "breakdown-cell-tooltip breakdown-cell-tooltip-node";
  }
  return "breakdown-cell-tooltip";
}

function renderTooltipBody(
  tooltip: BreakdownCellTooltip,
  build: BuildView | undefined,
  tree: TreeGraphView | undefined,
): JSX.Element | undefined {
  if (tooltip.kind === "lines") {
    return renderLinesContent(tooltip.lines);
  }
  if (tooltip.kind === "item") {
    const buildItem = build?.all_items.find((item) => item.id === tooltip.item_id);
    if (buildItem === undefined) {
      return undefined;
    }
    return <ItemCard raw={buildItem.raw} itemId={buildItem.id} />;
  }
  return (
    <PassiveNodePreview
      nodeId={tooltip.node_id}
      tree={tree}
      allocatedNodes={build?.allocated_nodes ?? EMPTY_NODES}
    />
  );
}

function tooltipRole(kind: BreakdownCellTooltip["kind"]): "tooltip" | undefined {
  if (kind !== "passive_node") {
    return "tooltip";
  }
  return undefined;
}

/**
 * Floating tooltip anchored to a hovered breakdown table cell (`CalcBreakdownControl:629-653`):
 * - `lines`: source-type totals (`Total from <Source>: ...`)
 * - `item`: build item tooltip card (`AddItemTooltip`)
 * - `passive_node`: 300×300 passive tree mini-preview (`nodeViewer`)
 */
function BreakdownCellTooltipPopup({
  tooltip,
  anchorRect,
  build,
  tree,
}: BreakdownCellTooltipPopupProps): JSX.Element | undefined {
  const popupRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: anchorRect.right + OFFSET_PX, top: anchorRect.top });

  useLayoutEffect(() => {
    setPos(clampTooltipPosition(anchorRect, popupRef.current, tooltip.kind));
  }, [anchorRect, tooltip]);

  const style = useMemo<React.CSSProperties>(
    () => ({ left: `${pos.left}px`, top: `${pos.top}px` }),
    [pos.left, pos.top],
  );
  const body = renderTooltipBody(tooltip, build, tree);
  if (body === undefined) {
    return undefined;
  }

  return (
    <div
      ref={popupRef}
      className={tooltipClassName(tooltip.kind)}
      role={tooltipRole(tooltip.kind)}
      style={style}
    >
      {body}
    </div>
  );
}

export { BreakdownCellTooltipPopup };
