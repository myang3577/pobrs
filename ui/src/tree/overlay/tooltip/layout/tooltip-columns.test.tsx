// Geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CSSProperties, JSX } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { tooltipColumnCount, useTooltipColumns } from "./tooltip-columns";
import { useRef } from "react";

afterEach(() => {
  vi.restoreAllMocks();
});

describe("tooltip column count", () => {
  it("keeps a tooltip that fits in one column", () => {
    expect(tooltipColumnCount([100, 200, 300], 600)).toBe(1);
  });

  it("starts a column at the first block that does not fit", () => {
    expect(tooltipColumnCount([100, 200, 400], 600)).toBe(2);
    expect(tooltipColumnCount([500, 200, 300, 400], 600)).toBe(3);
  });

  it("keeps a block taller than the area in a column of its own", () => {
    expect(tooltipColumnCount([900], 600)).toBe(1);
    expect(tooltipColumnCount([100, 900, 100], 600)).toBe(3);
  });
});

/**
 * Mocks element rects from `data-top` and `data-height` (or `tooltipBottom` on `.tree-tooltip`).
 */
function mockLayout(tooltipBottom = 700): void {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function rect(
    this: HTMLElement,
  ) {
    const top = Number(this.dataset["top"] ?? 0);
    let height = Number(this.dataset["height"] ?? 0);
    if (this.classList.contains("tree-tooltip")) {
      height = tooltipBottom - top;
    }
    return DOMRect.fromRect({ height, width: 300, x: 0, y: top });
  });
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(300);
}

const CONTENT = {};
const DEFAULT_TOPS = [50, 250, 550];
const TALL_DIFF_BLOCKS = [270, 270, 590];
const EVEN_BLOCKS = [280, 280, 290];
const PADDED_BLOCKS = [260, 290];

function blockTops(
  blocks: readonly number[] | undefined,
  headerHeight: number,
  paddingHalf: number,
): readonly number[] {
  if (blocks === undefined) {
    return DEFAULT_TOPS;
  }
  const tops: number[] = [];
  let cursor = 1 + headerHeight + paddingHalf;
  for (const height of blocks) {
    tops.push(cursor);
    cursor += height;
  }
  return tops;
}

function bodyStyleOf(paddingHalf: number): CSSProperties | undefined {
  if (paddingHalf <= 0) {
    return undefined;
  }
  return { paddingBottom: paddingHalf, paddingTop: paddingHalf };
}

interface HeaderAttrs {
  readonly className: string | undefined;
  readonly top: string;
  readonly height: string | undefined;
}

function headerAttrsOf(spanningHeaderHeight: number | undefined): HeaderAttrs {
  if (spanningHeaderHeight === undefined) {
    return { className: undefined, height: undefined, top: "0" };
  }
  return {
    className: "tree-tooltip-header",
    height: String(spanningHeaderHeight),
    top: "1",
  };
}

interface ColumnTooltipProps {
  readonly maxHeight: number;
  readonly spanningHeaderHeight?: number | undefined;
  readonly bodyPaddingY?: number | undefined;
  readonly blocks?: readonly number[] | undefined;
}

function ColumnTooltip({
  maxHeight,
  spanningHeaderHeight,
  bodyPaddingY = 0,
  blocks,
}: ColumnTooltipProps): JSX.Element {
  const ref = useRef<HTMLDivElement>(null);
  const columns = useTooltipColumns(ref, maxHeight, CONTENT);
  const paddingHalf = bodyPaddingY / 2;
  const tops = blockTops(blocks, spanningHeaderHeight ?? 0, paddingHalf);
  const header = headerAttrsOf(spanningHeaderHeight);
  let tooltipClass = "tree-tooltip";
  if (spanningHeaderHeight !== undefined) {
    tooltipClass = "tree-tooltip bordered-tooltip";
  }
  return (
    <>
      <style>{".bordered-tooltip { border: 1px solid transparent; }"}</style>
      <div ref={ref} className={tooltipClass} data-testid="tooltip" style={columns}>
        <div className={header.className} data-top={header.top} data-height={header.height}>
          Header
        </div>
        <div className="tree-tooltip-body" style={bodyStyleOf(paddingHalf)}>
          {tops.map((top, index) => (
            // Static test blocks keyed by position.
            // oxlint-disable-next-line react/no-array-index-key
            <div key={index} data-top={String(top)}>
              Block {index}
            </div>
          ))}
        </div>
      </div>
    </>
  );
}

describe("tree tooltip columns", () => {
  it("puts a tooltip taller than the tree into balanced columns with a gap", () => {
    mockLayout();
    render(<ColumnTooltip maxHeight={600} />);
    const { style } = screen.getByTestId("tooltip");
    expect({
      columnCount: style.columnCount,
      columnFill: style.columnFill,
      columnGap: style.columnGap,
      height: style.height,
      maxHeight: style.maxHeight,
      width: style.width,
    }).toStrictEqual({
      columnCount: "2",
      columnFill: "balance",
      columnGap: "16px",
      height: "",
      maxHeight: "600px",
      width: "616px",
    });
  });

  it("keeps a tooltip that fits in one column", () => {
    mockLayout();
    render(<ColumnTooltip maxHeight={800} />);
    const { style } = screen.getByTestId("tooltip");
    expect(style.columnCount).toBe("");
    expect(style.width).toBe("");
  });

  it("budgets a spanning header across every column so tall tooltips do not overflow", () => {
    // 1px top/bottom border + 40px header + [270, 270, 590] body = 1172px total.
    // Available per column = 600 - 2 - 40 = 558px -> 2 columns hold 1116px < 1130px -> needs 3.
    mockLayout(1172);
    render(<ColumnTooltip maxHeight={600} spanningHeaderHeight={40} blocks={TALL_DIFF_BLOCKS} />);
    const { style } = screen.getByTestId("tooltip");
    expect(style.columnCount).toBe("3");
  });

  it("subtracts the spanning header height from later columns when counting block breaks", () => {
    // 1px border + 40px header + [280, 280, 290] = 892px total.
    // Counting header only in col 1 would pack [280, 290] = 570 <= 598 into col 2;
    // With 558px per column, each block starts its own column (3 columns).
    mockLayout(892);
    render(<ColumnTooltip maxHeight={600} spanningHeaderHeight={40} blocks={EVEN_BLOCKS} />);
    const { style } = screen.getByTestId("tooltip");
    expect(style.columnCount).toBe("3");
  });

  it("budgets body vertical padding alongside the spanning header for every column", () => {
    // 1px top/bottom border + 40px header + 16px body padding + [260, 290] body = 608px total.
    // Available per column = 600 - 2 - 40 - 16 = 542px < 550px -> spills to 2 columns.
    mockLayout(608);
    render(
      <ColumnTooltip
        maxHeight={600}
        spanningHeaderHeight={40}
        bodyPaddingY={16}
        blocks={PADDED_BLOCKS}
      />,
    );
    const { style } = screen.getByTestId("tooltip");
    expect(style.columnCount).toBe("2");
  });
});
