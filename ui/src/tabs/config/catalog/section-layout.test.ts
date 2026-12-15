// @vitest-environment jsdom

// Sizes in pixels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { sectionPositions, viewHeight } from "./section-layout";

const THREE_COLUMNS = 1100;

describe(sectionPositions, () => {
  it("puts each section in its column while it fits", () => {
    const sections = [
      { column: 1, height: 200 },
      { column: 2, height: 300 },
      { column: 1, height: 100 },
      { column: 3, height: 50 },
    ];
    expect(sectionPositions(sections, { height: 1000, width: THREE_COLUMNS })).toStrictEqual([
      { column: 1, offset: 0 },
      { column: 2, offset: 0 },
      { column: 1, offset: 218 },
      { column: 3, offset: 0 },
    ]);
  });

  it("moves a section to the shortest column when its column is full or absent", () => {
    const sections = [
      { column: 1, height: 500 },
      { column: 1, height: 400 },
      { column: 3, height: 100 },
    ];
    expect(sectionPositions(sections, { height: 800, width: 740 })).toStrictEqual([
      { column: 1, offset: 0 },
      { column: 2, offset: 0 },
      { column: 2, offset: 418 },
    ]);
  });

  it("uses the wider sections of the Compare tab", () => {
    const sections = [
      { column: 1, height: 200 },
      { column: 3, height: 100 },
    ];
    const compare = { sectionGap: 24, sectionWidth: 560 };
    expect(sectionPositions(sections, { height: 1000, width: 1150 }, compare)).toStrictEqual([
      { column: 1, offset: 0 },
      { column: 2, offset: 0 },
    ]);
  });
});

/**
 * A grid at `top` pixels in the content of a tab of `height` pixels, scrolled by `scroll` pixels.
 */
function scrolledGrid(top: number, height: number, scroll: number): HTMLElement {
  const tab = document.createElement("div");
  tab.className = "tab-panel";
  const grid = document.createElement("div");
  tab.append(grid);
  Object.defineProperties(tab, {
    clientHeight: { value: height },
    getBoundingClientRect: { value: () => new DOMRect(0, 50, 1000, height) },
    scrollTop: { value: scroll },
  });
  Object.defineProperty(grid, "getBoundingClientRect", {
    value: () => new DOMRect(0, 50 + top - scroll, 1000, 2000),
  });
  return grid;
}

describe(viewHeight, () => {
  it("does not change when the tab scrolls", () => {
    expect(viewHeight(scrolledGrid(40, 800, 0))).toBe(760);
    expect(viewHeight(scrolledGrid(40, 800, 300))).toBe(760);
  });
});
