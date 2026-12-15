// Geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it, vi } from "vitest";
import { renderHook } from "@testing-library/react";
import { useDisplayItemScroll } from "./use-display-item-scroll";

/** A tab 1000 px wide with 1300 px of content, scrolled to `scrollLeft`. */
function scrollingPanel(scrollLeft: number): HTMLElement {
  const panel = document.createElement("section");
  vi.spyOn(panel, "scrollWidth", "get").mockReturnValue(1300);
  vi.spyOn(panel, "clientWidth", "get").mockReturnValue(1000);
  panel.scrollLeft = scrollLeft;
  return panel;
}

interface ScrollProps {
  readonly open: boolean;
  readonly openCount: number;
}

/** The scroll hook on `panel`, with no display item and no open yet. */
function renderScroll(panel: HTMLElement): (props: ScrollProps) => void {
  const panelRef = { current: panel };
  const { rerender } = renderHook(
    ({ open, openCount }: ScrollProps) => {
      useDisplayItemScroll(panelRef, open, openCount);
    },
    { initialProps: { open: false, openCount: 0 } },
  );
  return rerender;
}

describe("display item scroll of the Items tab", () => {
  it("scrolls to the display item when it opens, and back when it closes", () => {
    const panel = scrollingPanel(0);
    const rerender = renderScroll(panel);
    expect(panel.scrollLeft).toBe(0);
    rerender({ open: true, openCount: 1 });
    expect(panel.scrollLeft).toBe(300);
    rerender({ open: false, openCount: 1 });
    expect(panel.scrollLeft).toBe(0);
  });

  it("scrolls to the display item again when another item opens", () => {
    const panel = scrollingPanel(0);
    const rerender = renderScroll(panel);
    rerender({ open: true, openCount: 1 });
    panel.scrollLeft = 0;
    rerender({ open: true, openCount: 2 });
    expect(panel.scrollLeft).toBe(300);
  });

  it("keeps the scroll of the user while the same display item shows", () => {
    const panel = scrollingPanel(0);
    const rerender = renderScroll(panel);
    rerender({ open: true, openCount: 1 });
    panel.scrollLeft = 0;
    rerender({ open: true, openCount: 1 });
    expect(panel.scrollLeft).toBe(0);
  });
});
