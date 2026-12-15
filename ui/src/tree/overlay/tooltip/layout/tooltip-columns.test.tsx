// Geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { tooltipColumnCount, useTooltipColumns } from "./tooltip-columns";
import type { JSX } from "react";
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

/** The top of each block, from its `data-top`, in a one-column tooltip that ends at 700. */
function mockLayout(): void {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function rect(
    this: HTMLElement,
  ) {
    const top = Number(this.dataset["top"] ?? 0);
    let bottom = top;
    if (this.classList.contains("tree-tooltip")) {
      bottom = 700;
    }
    return DOMRect.fromRect({ height: bottom - top, width: 300, x: 0, y: top });
  });
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(300);
}

const CONTENT = {};

function ColumnTooltip({ maxHeight }: { readonly maxHeight: number }): JSX.Element {
  const ref = useRef<HTMLDivElement>(null);
  const columns = useTooltipColumns(ref, maxHeight, CONTENT);
  return (
    <div ref={ref} className="tree-tooltip" data-testid="tooltip" style={columns}>
      <div data-top="0">Header</div>
      <div className="tree-tooltip-body">
        <div data-top="50">Stats</div>
        <div data-top="250">Stat changes</div>
        <div data-top="550">Tips</div>
      </div>
    </div>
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
});
