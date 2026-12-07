// @vitest-environment jsdom

// Call counts of zero read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useUnsavedGuard } from "./use-unsaved-guard";

/** Renders the guard and requests one action. */
function requestOnce(dirty: boolean): {
  readonly action: ReturnType<typeof vi.fn<() => void>>;
  readonly guard: { readonly current: ReturnType<typeof useUnsavedGuard> };
} {
  const { result } = renderHook(() => useUnsavedGuard(dirty));
  const action = vi.fn<() => void>();
  act(() => {
    result.current.request(action);
  });
  return { action, guard: result };
}

describe("unsaved changes guard", () => {
  it("runs a requested action at once when the build is clean", () => {
    const { action, guard } = requestOnce(false);

    expect(action.mock.calls).toStrictEqual([[]]);
    expect(guard.current.pending).toBeUndefined();
  });

  it("holds the action of a dirty build until confirm, and runs it once", () => {
    const { action, guard } = requestOnce(true);
    const heldCalls = action.mock.calls.length;
    const held = guard.current.pending;
    act(() => {
      guard.current.confirm();
    });
    act(() => {
      guard.current.confirm();
    });

    expect([heldCalls, typeof held]).toStrictEqual([0, "function"]);
    expect(action.mock.calls).toStrictEqual([[]]);
    expect(guard.current.pending).toBeUndefined();
  });

  it("drops the held action on cancel", () => {
    const { action, guard } = requestOnce(true);
    act(() => {
      guard.current.cancel();
    });

    expect(action).not.toHaveBeenCalled();
    expect(guard.current.pending).toBeUndefined();
  });

  it("follows the latest dirty state", () => {
    const { result, rerender } = renderHook(
      ({ dirty }: { readonly dirty: boolean }) => useUnsavedGuard(dirty),
      { initialProps: { dirty: true } },
    );
    rerender({ dirty: false });
    const action = vi.fn<() => void>();
    act(() => {
      result.current.request(action);
    });

    expect(action.mock.calls).toStrictEqual([[]]);
  });
});
