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

describe("display item scroll of the Items tab", () => {
  it("scrolls to the display item when it opens, and back when it closes", () => {
    const panelRef = { current: scrollingPanel(0) };
    const { rerender } = renderHook(
      ({ open }: { readonly open: boolean }) => {
        useDisplayItemScroll(panelRef, open);
      },
      { initialProps: { open: false } },
    );
    expect(panelRef.current.scrollLeft).toBe(0);
    rerender({ open: true });
    expect(panelRef.current.scrollLeft).toBe(300);
    rerender({ open: false });
    expect(panelRef.current.scrollLeft).toBe(0);
  });
});
