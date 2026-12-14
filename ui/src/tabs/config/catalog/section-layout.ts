// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { RefObject } from "react";
import { useLayoutEffect } from "react";

/** Width and gaps of the sections of upstream, in pixels. */
const SECTION_WIDTH = 360;
const COLUMN_GAP = 10;
const SECTION_GAP = 18;
/** Upstream keeps a section in its column only with this space below it. */
const FIT_MARGIN = 28;
const FIRST = 0;
const ONE = 1;

interface SectionSize {
  /** Preferred column, numbered from one. `NaN` without one. */
  readonly column: number;
  readonly height: number;
}

interface SectionPosition {
  /** Column, numbered from one. */
  readonly column: number;
  /** Distance from the top of the column. */
  readonly offset: number;
}

/** The column that a section takes: its own while it fits, or else the shortest. */
function columnOf(heights: readonly number[], section: SectionSize, height: number): number {
  const top = heights[section.column - ONE];
  if (top !== undefined && top + section.height + FIT_MARGIN <= height) {
    return section.column - ONE;
  }
  return heights.indexOf(Math.min(...heights));
}

/**
 * The column and offset of each section, as upstream packs them: a section stays in its preferred
 * column while it fits the height of the view, and else goes to the shortest column.
 */
function sectionPositions(
  sections: readonly SectionSize[],
  width: number,
  height: number,
): readonly SectionPosition[] {
  const count = Math.max(ONE, Math.floor((width + COLUMN_GAP) / (SECTION_WIDTH + COLUMN_GAP)));
  const heights = Array.from({ length: count }, () => FIRST);
  return sections.map((section) => {
    const column = columnOf(heights, section, height);
    const offset = heights[column] ?? FIRST;
    heights[column] = offset + section.height + SECTION_GAP;
    return { column: column + ONE, offset };
  });
}

/**
 * The height that the sections can fill: from the top of the grid to the bottom of the tab, as if
 * the tab had no scroll. Upstream packs the sections in the fixed height of its view, so a scroll
 * does not move them.
 */
function viewHeight(grid: HTMLElement): number {
  const tab = grid.closest(".tab-panel");
  if (tab === null) {
    return (
      document.documentElement.clientHeight - grid.getBoundingClientRect().top - globalThis.scrollY
    );
  }
  const offset = grid.getBoundingClientRect().top - tab.getBoundingClientRect().top;
  return tab.clientHeight - offset - tab.scrollTop;
}

function layoutSections(grid: HTMLElement): void {
  const sections = [...grid.querySelectorAll<HTMLElement>(":scope > .config-section")];
  const sizes = sections.map((section) => ({
    column: Number(section.dataset["column"]),
    height: section.offsetHeight,
  }));
  const positions = sectionPositions(sizes, grid.clientWidth, viewHeight(grid));
  for (const [index, section] of sections.entries()) {
    const position = positions[index];
    if (position !== undefined) {
      section.style.gridColumn = String(position.column);
      section.style.marginTop = `${position.offset}px`;
    }
  }
}

/** Places the sections again when the grid or a section resizes. Returns the cleanup. */
function observeSections(grid: HTMLElement | null): (() => void) | undefined {
  // The test DOM has no ResizeObserver.
  if (grid === null || typeof ResizeObserver === "undefined") {
    return undefined;
  }
  const observer = new ResizeObserver(() => {
    layoutSections(grid);
  });
  observer.observe(grid);
  for (const child of grid.children) {
    observer.observe(child);
  }
  return (): void => {
    observer.disconnect();
  };
}

/** Places the sections of the grid in columns after each render and resize. */
function useSectionLayout(ref: RefObject<HTMLDivElement | null>): void {
  useLayoutEffect(() => {
    if (ref.current !== null) {
      layoutSections(ref.current);
    }
    return observeSections(ref.current);
  });
}

export { sectionPositions, useSectionLayout, viewHeight };
