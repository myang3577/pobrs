// Geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AnchorPlacement } from "./use-viewport-tooltip";
import type { JSX } from "react";
import { ViewportTooltip } from "./ViewportTooltip";
import { useRef } from "react";

interface MockObserverControl {
  readonly observe: ReturnType<typeof vi.fn<(target: Element) => void>>;
  readonly disconnect: ReturnType<typeof vi.fn<() => void>>;
  readonly trigger: () => void;
}

/** Installs a mock `ResizeObserver` on `globalThis` and returns handles to drive and assert it. */
function installMockResizeObserver(): MockObserverControl {
  const triggers: (() => void)[] = [];
  const observe = vi.fn<(target: Element) => void>();
  const disconnect = vi.fn<() => void>();
  class MockResizeObserver implements ResizeObserver {
    public constructor(onResize: ResizeObserverCallback) {
      triggers.push(() => {
        onResize([], this);
      });
    }

    public observe = observe;

    public disconnect = disconnect;

    public unobserve = vi.fn<() => void>();
  }
  vi.stubGlobal("ResizeObserver", MockResizeObserver);
  return {
    disconnect,
    observe,
    trigger: (): void => {
      for (const fire of triggers) {
        fire();
      }
    },
  };
}

function mockTooltipGeometry(
  anchor: Readonly<DOMRectInit>,
  size: { readonly width: number; readonly height: () => number },
): void {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(
    DOMRect.fromRect(anchor),
  );
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(size.width);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(size.height);
}

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function TooltipHost({
  placement,
}: {
  readonly placement?: AnchorPlacement | undefined;
}): JSX.Element {
  const anchorRef = useRef<HTMLDivElement>(null);
  return (
    <div className="host">
      <div ref={anchorRef} data-testid="anchor" />
      <ViewportTooltip
        anchorRef={anchorRef}
        placement={placement}
        className="item-preview"
        role="tooltip"
      >
        <span>Tooltip body</span>
      </ViewportTooltip>
    </div>
  );
}

describe("viewport tooltip", () => {
  it("stays in its parent DOM tree and positions beside the anchor", () => {
    mockTooltipGeometry(
      { height: 24, width: 200, x: 100, y: 150 },
      { height: () => 180, width: 260 },
    );
    const { container } = render(<TooltipHost />);
    const tooltip = screen.getByRole("tooltip");

    expect(container.contains(tooltip)).toBe(true);
    expect(tooltip.className).toBe("item-preview");
    expect([tooltip.style.left, tooltip.style.top]).toStrictEqual(["305px", "150px"]);
  });

  it("re-clamps via ResizeObserver when async content grows", () => {
    const observer = installMockResizeObserver();
    let height = 120;
    mockTooltipGeometry(
      { height: 20, width: 300, x: 40, y: 500 },
      { height: () => height, width: 280 },
    );
    render(<TooltipHost />);
    const tooltip = screen.getByRole("tooltip");

    expect(observer.observe).toHaveBeenCalledWith(tooltip);
    expect([tooltip.style.left, tooltip.style.top]).toStrictEqual(["345px", "500px"]);

    height = 600;
    act(() => {
      observer.trigger();
    });
    expect(tooltip.style.top).toBe(`${globalThis.innerHeight - 604}px`);
  });

  it("disconnects its ResizeObserver on unmount", () => {
    const observer = installMockResizeObserver();
    mockTooltipGeometry(
      { height: 20, width: 300, x: 40, y: 200 },
      { height: () => 120, width: 280 },
    );
    const { unmount } = render(<TooltipHost />);

    expect(observer.disconnect).not.toHaveBeenCalled();
    unmount();
    expect(observer.disconnect.mock.calls).toStrictEqual([[]]);
  });
});
