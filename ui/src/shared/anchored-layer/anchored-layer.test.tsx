// Geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { AnchoredLayer } from "./AnchoredLayer";
import type { JSX } from "react";
import { useRef } from "react";

function rectAt(top: number): DOMRect {
  return DOMRect.fromRect({ height: 20, width: 300, x: 40, y: top });
}

function Anchored(): JSX.Element {
  const anchorRef = useRef<HTMLDivElement>(null);
  return (
    <div className="scroller">
      <div ref={anchorRef} data-testid="anchor" />
      <AnchoredLayer anchorRef={anchorRef} className="test-layer">
        <span>Layer</span>
      </AnchoredLayer>
    </div>
  );
}

/** Renders the layer below an anchor at the top that `top` reads, and returns the layer. */
function renderAt(top: () => number): {
  readonly container: HTMLElement;
  readonly layer: HTMLElement | null;
} {
  const { container } = render(<Anchored />);
  screen.getByTestId("anchor").getBoundingClientRect = (): DOMRect => rectAt(top());
  fireEvent(globalThis.window, new Event("resize"));
  return { container, layer: screen.getByText("Layer").parentElement };
}

describe("anchored layer", () => {
  it("shows over the page, outside the containers of the anchor", () => {
    const { container, layer } = renderAt(() => 100);
    expect(container.contains(layer)).toBe(false);
    expect(layer?.parentElement).toBe(document.body);
    expect(layer?.className).toBe("anchored-layer test-layer");
  });

  it("shows below the anchor, as wide as the anchor, and follows a scroll", () => {
    let top = 100;
    const { container, layer } = renderAt(() => top);
    expect([layer?.style.left, layer?.style.top, layer?.style.width]).toStrictEqual([
      "40px",
      "120px",
      "300px",
    ]);
    top = 60;
    act(() => {
      container.querySelector(".scroller")?.dispatchEvent(new Event("scroll"));
    });
    expect(layer?.style.top).toBe("80px");
  });
});
