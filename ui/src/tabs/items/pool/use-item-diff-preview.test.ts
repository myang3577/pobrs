// @vitest-environment jsdom

// Test bodies read as one sequence of hook state transitions.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { act, fireEvent, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiffVisibilityProvider } from "../../../shared/diff-visibility/DiffVisibilityContext";
import type { ItemDiffPreview } from "../../../backend/types";
import type { PreviewEquipFn } from "./use-item-diff-preview";
import { createDeferred } from "../../../testing/test-support";
import { useItemDiffPreviews } from "./use-item-diff-preview";

type PreviewDeferred = ReturnType<typeof createDeferred<ItemDiffPreview>>;

function previewOf(slot: string, lifeDelta: number): ItemDiffPreview {
  return {
    deltas: [
      {
        after: 100 + lifeDelta,
        before: 100,
        delta: lifeDelta,
        improved: lifeDelta > 0,
        line: `${lifeDelta} Life`,
        stat: "Life",
      },
    ],
    slot,
  };
}

function createDeferredPair(): {
  readonly first: PreviewDeferred;
  readonly fn: ReturnType<typeof vi.fn<PreviewEquipFn>>;
  readonly second: PreviewDeferred;
} {
  const first = createDeferred<ItemDiffPreview>();
  const second = createDeferred<ItemDiffPreview>();
  const fn = vi
    .fn<PreviewEquipFn>()
    .mockReturnValueOnce(first.promise)
    .mockReturnValueOnce(second.promise);
  return { first, fn, second };
}

async function advanceDebounce(): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(160);
  });
}

async function flushMicrotasks(): Promise<void> {
  await act(async () => {
    await Promise.resolve();
  });
}

afterEach(() => {
  vi.useRealTimers();
});

describe(useItemDiffPreviews, () => {
  it("drops late responses from an older build revision and runs a fresh preview", async () => {
    vi.useFakeTimers();
    const { first, fn, second } = createDeferredPair();

    const { result, rerender } = renderHook(
      ({ revision }) =>
        useItemDiffPreviews(fn, { rawText: "Rarity: RARE\nBelt", revision, slots: ["Belt"] }),
      { initialProps: { revision: 1 } },
    );

    await advanceDebounce();
    expect(fn).toHaveBeenCalledExactlyOnceWith("Belt", "Rarity: RARE\nBelt");

    rerender({ revision: 2 });
    expect(result.current).toStrictEqual([]);

    first.resolve(previewOf("Belt", 50));
    await flushMicrotasks();
    expect(result.current).toStrictEqual([]);

    await advanceDebounce();
    expect(fn).toHaveBeenCalledTimes(2);

    second.resolve(previewOf("Belt", 80));
    await flushMicrotasks();
    expect(result.current).toStrictEqual([previewOf("Belt", 80)]);
  });

  it("ignores out-of-order responses when inputs change before resolution", async () => {
    vi.useFakeTimers();
    const { first, fn, second } = createDeferredPair();

    const { result, rerender } = renderHook(
      ({ rawText }) => useItemDiffPreviews(fn, { rawText, revision: 1, slots: ["Ring 1"] }),
      { initialProps: { rawText: "Rarity: RARE\nRing A" } },
    );

    await advanceDebounce();
    rerender({ rawText: "Rarity: RARE\nRing B" });
    await advanceDebounce();

    second.resolve(previewOf("Ring 1", 30));
    await flushMicrotasks();
    expect(result.current).toStrictEqual([previewOf("Ring 1", 30)]);

    first.resolve(previewOf("Ring 1", 99));
    await flushMicrotasks();
    expect(result.current).toStrictEqual([previewOf("Ring 1", 30)]);
  });

  it("clears the preview when a request fails", async () => {
    vi.useFakeTimers();
    const fn = vi
      .fn<PreviewEquipFn>()
      .mockResolvedValueOnce(previewOf("Belt", 40))
      .mockRejectedValueOnce(new Error("no game data"));

    const { result, rerender } = renderHook(
      ({ rawText }) => useItemDiffPreviews(fn, { rawText, revision: 1, slots: ["Belt"] }),
      { initialProps: { rawText: "Rarity: RARE\nBelt A" } },
    );

    await advanceDebounce();
    expect(result.current).toStrictEqual([previewOf("Belt", 40)]);

    rerender({ rawText: "Rarity: RARE\nBelt B" });
    await advanceDebounce();
    expect(result.current).toStrictEqual([]);
  });

  it("does not invoke preview when disabled or inputs are blank", async () => {
    vi.useFakeTimers();
    const fn = vi.fn<PreviewEquipFn>().mockResolvedValue(previewOf("Belt", 10));

    const disabled = renderHook(() =>
      useItemDiffPreviews(undefined, { rawText: "Rarity: NORMAL", revision: 1, slots: ["Belt"] }),
    );
    const blankSlot = renderHook(() =>
      useItemDiffPreviews(fn, { rawText: "Rarity: NORMAL", revision: 1, slots: ["   "] }),
    );
    const blankRaw = renderHook(() =>
      useItemDiffPreviews(fn, { rawText: "   ", revision: 1, slots: ["Belt"] }),
    );

    await advanceDebounce();
    expect(fn).not.toHaveBeenCalled();
    expect(disabled.result.current).toStrictEqual([]);
    expect(blankSlot.result.current).toStrictEqual([]);
    expect(blankRaw.result.current).toStrictEqual([]);
  });

  it("previews every slot in order and drops slots whose preview fails", async () => {
    vi.useFakeTimers();
    const fn = vi
      .fn<PreviewEquipFn>()
      .mockResolvedValueOnce(previewOf("Ring 1", 6))
      .mockRejectedValueOnce(new Error("invalid slot"))
      .mockResolvedValueOnce(previewOf("Ring 3", 6));

    const { result } = renderHook(() =>
      useItemDiffPreviews(fn, {
        rawText: "Rarity: RARE\nRing",
        revision: 1,
        slots: ["Ring 1", "Ring 2", "Ring 3"],
      }),
    );

    await advanceDebounce();
    expect(fn.mock.calls.map(([slot]) => slot)).toStrictEqual(["Ring 1", "Ring 2", "Ring 3"]);
    expect(result.current).toStrictEqual([previewOf("Ring 1", 6), previewOf("Ring 3", 6)]);
  });

  it("keeps one debounced request when the caller passes a new slot array each render", async () => {
    vi.useFakeTimers();
    const fn = vi.fn<PreviewEquipFn>().mockResolvedValue(previewOf("Belt", 5));

    const { rerender } = renderHook(() =>
      useItemDiffPreviews(fn, { rawText: "Rarity: RARE\nBelt", revision: 1, slots: ["Belt"] }),
    );
    rerender();
    rerender();

    await advanceDebounce();
    expect(fn).toHaveBeenCalledExactlyOnceWith("Belt", "Rarity: RARE\nBelt");
  });

  it("skips IPC preview requests while Ctrl+D hides diffs", async () => {
    vi.useFakeTimers();
    const fn = vi.fn<PreviewEquipFn>().mockResolvedValue(previewOf("Belt", 5));

    const { result } = renderHook(
      () =>
        useItemDiffPreviews(fn, { rawText: "Rarity: RARE\nBelt", revision: 1, slots: ["Belt"] }),
      { wrapper: DiffVisibilityProvider },
    );
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });

    await advanceDebounce();
    expect(fn).not.toHaveBeenCalled();
    expect(result.current).toStrictEqual([]);
  });
});
