// Geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AnchorPlacement } from "./use-viewport-tooltip";
import { AnchoredLayer } from "./AnchoredLayer";
import type { JSX } from "react";
import { useRef } from "react";

afterEach(() => {
  vi.restoreAllMocks();
});

function rectAt(top: number): DOMRect {
  return DOMRect.fromRect({ height: 20, width: 300, x: 40, y: top });
}

function Anchored({
  placement,
}: {
  readonly placement?: AnchorPlacement | undefined;
}): JSX.Element {
  const anchorRef = useRef<HTMLDivElement>(null);
  return (
    <div className="scroller">
      <div ref={anchorRef} data-testid="anchor" />
      <AnchoredLayer anchorRef={anchorRef} placement={placement} className="test-layer">
        <span>Layer</span>
      </AnchoredLayer>
    </div>
  );
}

/** Renders the layer anchored at the top that `top` reads, and returns the layer. */
function renderAt(
  top: () => number,
  placement?: AnchorPlacement,
): {
  readonly container: HTMLElement;
  readonly layer: HTMLElement | null;
} {
  const { container } = render(<Anchored placement={placement} />);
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

  it("clamps a beside tooltip inside the window when it would pass the bottom", () => {
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(280);
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(600);
    const { layer } = renderAt(() => 500, "beside");
    expect([layer?.style.left, layer?.style.top, layer?.style.width]).toStrictEqual([
      "345px",
      `${globalThis.innerHeight - 604}px`,
      "",
    ]);
  });

  it("uses the anchor width for below-layer horizontal clamping before width applies", () => {
    const anchorLeft = globalThis.innerWidth - 310;
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(500);
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(200);
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(
      DOMRect.fromRect({ height: 20, width: 300, x: anchorLeft, y: 100 }),
    );
    render(<Anchored placement="below" />);
    const layer = screen.getByText("Layer").parentElement;
    expect([layer?.style.left, layer?.style.top, layer?.style.width]).toStrictEqual([
      `${anchorLeft}px`,
      "120px",
      "300px",
    ]);
  });
});
