// @vitest-environment jsdom

// Frame counts and times read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { RING_FRAME_MS, ringClock, useRingAnimation } from "./ring-animation";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderHook } from "@testing-library/react";

/** A `prefers-reduced-motion` query that the test can change. */
function stubReducedMotion(reduce: boolean): { change: (next: boolean) => void } {
  const listeners = new Set<() => void>();
  const query = {
    addEventListener: (_type: string, listener: () => void): void => {
      listeners.add(listener);
    },
    matches: reduce,
    removeEventListener: (_type: string, listener: () => void): void => {
      listeners.delete(listener);
    },
  };
  vi.stubGlobal("matchMedia", () => query);
  return {
    change: (next) => {
      query.matches = next;
      for (const listener of listeners) {
        listener();
      }
    },
  };
}

function setHidden(hidden: boolean): void {
  Object.defineProperty(document, "hidden", { configurable: true, value: hidden });
  document.dispatchEvent(new Event("visibilitychange"));
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  setHidden(false);
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe(useRingAnimation, () => {
  it("redraws 10 times a second while active", () => {
    stubReducedMotion(false);
    const redraw = vi.fn<() => void>();
    renderHook(() => {
      useRingAnimation(true, redraw);
    });
    vi.advanceTimersByTime(RING_FRAME_MS * 10);

    expect(RING_FRAME_MS).toBe(100);
    expect(redraw).toHaveBeenCalledTimes(10);
  });

  it("does not redraw while inactive, and stops when it becomes inactive", () => {
    stubReducedMotion(false);
    const redraw = vi.fn<() => void>();
    const { rerender } = renderHook(
      (props: Readonly<{ active: boolean }>) => {
        useRingAnimation(props.active, redraw);
      },
      { initialProps: { active: false } },
    );
    vi.advanceTimersByTime(RING_FRAME_MS * 5);
    expect(redraw).not.toHaveBeenCalled();
    rerender({ active: true });
    vi.advanceTimersByTime(RING_FRAME_MS * 2);
    rerender({ active: false });
    vi.advanceTimersByTime(RING_FRAME_MS * 5);

    expect(redraw).toHaveBeenCalledTimes(2);
  });

  it("stops while the document is hidden and redraws once when it shows again", () => {
    stubReducedMotion(false);
    const redraw = vi.fn<() => void>();
    renderHook(() => {
      useRingAnimation(true, redraw);
    });
    setHidden(true);
    vi.advanceTimersByTime(RING_FRAME_MS * 5);
    expect(redraw).not.toHaveBeenCalled();
    setHidden(false);
    // One redraw when the document shows, and one a frame later.
    vi.advanceTimersByTime(RING_FRAME_MS);

    expect(redraw).toHaveBeenCalledTimes(2);
  });

  it("does not animate with reduced motion, and redraws once when the preference changes", () => {
    const motion = stubReducedMotion(true);
    const redraw = vi.fn<() => void>();
    renderHook(() => {
      useRingAnimation(true, redraw);
    });
    vi.advanceTimersByTime(RING_FRAME_MS * 5);
    expect(redraw).not.toHaveBeenCalled();
    motion.change(false);
    vi.advanceTimersByTime(RING_FRAME_MS);

    expect(redraw).toHaveBeenCalledTimes(2);
  });
});

describe(ringClock, () => {
  it("is the time of the page, and 0 with reduced motion, as upstream without animations", () => {
    stubReducedMotion(false);
    vi.setSystemTime(0);
    vi.advanceTimersByTime(1234);
    expect(ringClock()).toBe(performance.now());
    stubReducedMotion(true);

    expect(ringClock()).toBe(0);
  });
});
