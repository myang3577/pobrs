// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import "./tooltip-columns.css";
import type { CSSProperties, RefObject } from "react";
import { useLayoutEffect, useState } from "react";

/**
 * The number of columns of a tooltip whose blocks have these heights, in an area `maxHeight`
 * high. Like upstream `Tooltip:CalculateColumns`, a block that does not fit below the blocks of
 * a column starts the next column.
 */
function tooltipColumnCount(heights: readonly number[], maxHeight: number): number {
  let columns = 1;
  let used = 0;
  for (const height of heights) {
    if (used > 0 && used + height > maxHeight) {
      columns += 1;
      used = 0;
    }
    used += height;
  }
  return columns;
}

/** A computed length in pixels. An unset length is 0. */
function px(value: string): number {
  return Number(value.replace(/px$/u, ""));
}

/** The padding and the border of the tooltip. */
interface TooltipFrame {
  /** The left and right padding. It also separates the columns. */
  readonly paddingX: number;
  readonly width: number;
  readonly height: number;
  readonly bottom: number;
}

function tooltipFrame(tooltip: HTMLElement): TooltipFrame {
  const style = getComputedStyle(tooltip);
  const paddingX = px(style.paddingLeft) + px(style.paddingRight);
  const bottom = px(style.paddingBottom) + px(style.borderBottomWidth);
  return {
    bottom,
    height: bottom + px(style.paddingTop) + px(style.borderTopWidth),
    paddingX,
    width: paddingX + px(style.borderLeftWidth) + px(style.borderRightWidth),
  };
}

/** The blocks of the tooltip: the header, and each section of the body. */
function tooltipBlocks(tooltip: HTMLElement): readonly Element[] {
  return [
    ...tooltip.querySelectorAll(
      ":scope > :not(.tree-tooltip-body), :scope > .tree-tooltip-body > *",
    ),
  ];
}

/** The height of each block, with the space to the next block, in the one-column layout. */
function measureBlockHeights(blocks: readonly Element[], contentBottom: number): readonly number[] {
  const tops = blocks.map((block) => block.getBoundingClientRect().top);
  return tops.map((top, index) => (tops[index + 1] ?? contentBottom) - top);
}

/** Minimum gap between columns when the tooltip uses a 3-slice header (`padding: 0`). */
const MIN_COLUMN_GAP = 16;

interface ColumnSpec {
  readonly count: number;
  readonly frame: TooltipFrame;
  readonly maxHeight: number;
}

function multiColumnStyle(tooltip: HTMLElement, spec: ColumnSpec): CSSProperties {
  const { count, frame, maxHeight } = spec;
  const gap = Math.max(MIN_COLUMN_GAP, frame.paddingX);
  const columnWidth = tooltip.offsetWidth - frame.width;
  return {
    columnCount: count,
    columnFill: "balance",
    columnGap: gap,
    columnRule: "1px solid var(--border)",
    maxHeight,
    maxWidth: "none",
    width: count * columnWidth + (count - 1) * gap + frame.width,
  };
}

/**
 * The column style of a one-column tooltip taller than `maxHeight`, or `undefined` when it fits.
 * Balanced columns with a vertical rule avoid an oversized border around short trailing tips.
 */
function columnStyle(tooltip: HTMLElement | null, maxHeight: number): CSSProperties | undefined {
  if (tooltip === null) {
    return undefined;
  }
  const frame = tooltipFrame(tooltip);
  const contentBottom = tooltip.getBoundingClientRect().bottom - frame.bottom;
  const count = tooltipColumnCount(
    measureBlockHeights(tooltipBlocks(tooltip), contentBottom),
    maxHeight - frame.height,
  );
  if (count === 1) {
    return undefined;
  }
  return multiColumnStyle(tooltip, { count, frame, maxHeight });
}

interface MeasuredColumns {
  readonly content: object;
  readonly maxHeight: number;
  readonly style: CSSProperties | undefined;
}

/** The measure of this content in this height, if there is one. */
function measureOf(
  measured: MeasuredColumns | undefined,
  content: object,
  maxHeight: number,
): MeasuredColumns | undefined {
  if (measured?.content !== content || measured.maxHeight !== maxHeight) {
    return undefined;
  }
  return measured;
}

/**
 * The column style of the node tooltip. `content` changes identity when the lines change: the new
 * lines show in one column first, and their measure sets the columns before the browser paints.
 */
function useTooltipColumns(
  tooltipRef: RefObject<HTMLElement | null>,
  maxHeight: number,
  content: object,
): CSSProperties | undefined {
  const [measured, setMeasured] = useState<MeasuredColumns>();
  const current = measureOf(measured, content, maxHeight);
  useLayoutEffect(() => {
    if (current === undefined) {
      setMeasured({ content, maxHeight, style: columnStyle(tooltipRef.current, maxHeight) });
    }
  }, [content, current, maxHeight, tooltipRef]);
  return current?.style;
}

export { tooltipColumnCount, useTooltipColumns };
