// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import type { Game } from "../backend/types";
import { useGameList } from "./use-game-list";

type ListFn = (game: Game) => Promise<readonly string[]>;

describe(useGameList, () => {
  it("waits for loaded data, then loads the list", async () => {
    const list = vi.fn<ListFn>().mockResolvedValue(["a"]);
    const { result, rerender } = renderHook(
      ({ loaded }) => useGameList(list, "poe1", { enabled: true, loaded }),
      { initialProps: { loaded: false } },
    );
    expect(result.current).toMatchObject({ items: [], status: "unloaded" });
    expect(list).not.toHaveBeenCalled();

    rerender({ loaded: true });
    expect(result.current.status).toBe("loading");
    await waitFor(() => {
      expect(result.current).toMatchObject({ items: ["a"], status: "ready" });
    });
    expect(list).toHaveBeenCalledExactlyOnceWith("poe1");
  });

  it("reports a failure instead of an empty list", async () => {
    const list = vi.fn<ListFn>().mockRejectedValue(new Error("ipc down"));
    const { result } = renderHook(() => useGameList(list, "poe1", { enabled: true, loaded: true }));
    await waitFor(() => {
      expect(result.current.status).toBe("error");
    });
    expect(result.current.error).toBe("ipc down");
  });

  it("does not load while disabled", () => {
    const list = vi.fn<ListFn>().mockResolvedValue([]);
    const { result } = renderHook(() =>
      useGameList(list, "poe1", { enabled: false, loaded: true }),
    );
    expect(result.current.status).toBe("loading");
    expect(list).not.toHaveBeenCalled();
  });
});
