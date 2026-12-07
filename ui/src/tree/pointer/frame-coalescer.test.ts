// @vitest-environment jsdom

// Zoom factors, pan points, and queued values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Dispatch, SetStateAction } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FrameCoalescer } from "./frame-coalescer";
import type { ViewTransform } from "../tree-geometry";
import { frameCoalescer } from "./frame-coalescer";
import { renderHook } from "@testing-library/react";
import { useViewSteps } from "./use-view-steps";
import { zoomAt } from "../tree-geometry";

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
});

afterEach(() => {
  vi.useRealTimers();
});

interface SumCoalescer {
  readonly applied: number[];
  readonly coalescer: FrameCoalescer<number>;
}

/** A coalescer that records each applied value and merges values by their sum. */
function sumCoalescer(): SumCoalescer {
  const applied: number[] = [];
  const coalescer = frameCoalescer<number>(
    (value) => {
      applied.push(value);
    },
    (older, newer) => older + newer,
  );
  return { applied, coalescer };
}

/** Queues each value in turn, as separate events do. */
function queueAll(coalescer: FrameCoalescer<number>, values: readonly number[]): void {
  for (const value of values) {
    coalescer.queue(value);
  }
}

describe(frameCoalescer, () => {
  it("applies the first value at once and merges a burst into one value for each frame", () => {
    const { applied, coalescer } = sumCoalescer();
    queueAll(coalescer, [1]);
    expect(applied).toStrictEqual([1]);
    queueAll(coalescer, [2, 3]);
    expect(applied).toStrictEqual([1]);
    vi.advanceTimersToNextFrame();
    expect(applied).toStrictEqual([1, 5]);
  });

  it("waits for a frame after a merged value, and applies at once after a quiet frame", () => {
    const { applied, coalescer } = sumCoalescer();
    queueAll(coalescer, [1, 2]);
    vi.advanceTimersToNextFrame();
    queueAll(coalescer, [4]);
    expect(applied).toStrictEqual([1, 2]);
    vi.advanceTimersToNextFrame();
    vi.advanceTimersToNextFrame();
    queueAll(coalescer, [8]);
    expect(applied).toStrictEqual([1, 2, 4, 8]);
  });

  it("applies the pending value on flush, and drops it on cancel", () => {
    const { applied, coalescer } = sumCoalescer();
    queueAll(coalescer, [1, 2]);
    coalescer.flush();
    queueAll(coalescer, [4]);
    coalescer.cancel();
    vi.advanceTimersToNextFrame();
    expect(applied).toStrictEqual([1, 2]);
    expect(vi.getTimerCount()).toBe(0);
  });
});

type ViewSetter = Dispatch<SetStateAction<ViewTransform | undefined>>;

interface ViewStore {
  readonly setView: ReturnType<typeof vi.fn<ViewSetter>>;
  view: ViewTransform | undefined;
}

/** A view setter that applies each update to `store.view`, as React state would. */
function viewStore(): ViewStore {
  const store: ViewStore = {
    setView: vi.fn<ViewSetter>((update) => {
      if (typeof update === "function") {
        store.view = update(store.view);
        return;
      }
      store.view = update;
    }),
    view: undefined,
  };
  return store;
}

const FIT: ViewTransform = { offsetX: 0, offsetY: 0, scale: 1 };

describe(useViewSteps, () => {
  it("zooms at once on the first wheel step and merges the burst on the next frame", () => {
    const store = viewStore();
    const { result } = renderHook(() => useViewSteps(store.setView));
    const point = { x: 10, y: 20 };
    for (const factor of [2, 1.5, 1.5]) {
      result.current.zoom.queue({ factor, fit: FIT, point });
    }
    // Only the first step applied before the frame.
    expect(store.view).toStrictEqual(zoomAt(FIT, 2, point));
    vi.advanceTimersToNextFrame();
    expect([store.setView.mock.calls.length, store.view]).toStrictEqual([
      2,
      zoomAt(FIT, 4.5, point),
    ]);
  });

  it("pans by the whole drag of a burst, and cancels the frame on unmount", () => {
    const store = viewStore();
    const { result, unmount } = renderHook(() => useViewSteps(store.setView));
    for (const [from, to] of [
      [0, 5],
      [5, 9],
      [9, 12],
    ] as const) {
      result.current.pan.queue({ fit: FIT, from: { x: from, y: 0 }, to: { x: to, y: 0 } });
    }
    unmount();
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersToNextFrame();
    // Only the first step applied: unmount dropped the merged rest of the drag.
    expect(store.view).toStrictEqual({ offsetX: 5, offsetY: 0, scale: 1 });
  });
});
