// @vitest-environment jsdom

// Test bodies read as one sequence of async search lifecycle steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

import type { IpcClient, TimelessSeedSearchResult } from "../../../backend/types";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_TIMELESS_FINDER } from "../../../backend/build-files/view-state";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import { createDeferred } from "../../../testing/test-support";
import { createMockClient } from "../../../backend/mock-backend";
import { useTimelessSearch } from "./use-timeless-search";

const NO_ERROR: string | undefined = undefined;

describe(useTimelessSearch, () => {
  it("ignores stale responses after clear or a newer search request", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>", "new");

    const first = createDeferred<TimelessSeedSearchResult>();
    const second = createDeferred<TimelessSeedSearchResult>();
    const findTimelessSeeds = vi
      .fn<IpcClient["findTimelessSeeds"]>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const actions: TimelessFinderActions = {
      findTimelessSeeds,
      onApply: vi.fn<TimelessFinderActions["onApply"]>().mockResolvedValue(NO_ERROR),
      onSave: vi.fn<TimelessFinderActions["onSave"]>(),
      saved: DEFAULT_TIMELESS_FINDER,
      timelessFallbackWeights: mock.timelessFallbackWeights,
      timelessFinderCatalog: mock.timelessFinderCatalog,
    };

    const { result } = renderHook(() => useTimelessSearch(actions, vi.fn<() => void>()));
    const request = {
      allocated_only: false,
      conqueror: "Kaom",
      fallback_filters: [],
      filters: [
        { min_weight: 0, mod_id: "karui_notable_double_damage", second_weight: 1, weight: 1 },
      ],
      jewel_type: 2,
      node_distance: 0,
      protected_nodes: [],
      socket_node_id: 8,
      unweighted_desired_ids: [],
    };
    const stalePayload: TimelessSeedSearchResult = {
      jewel_type: 2,
      results: [],
      seeds_scanned: 1,
      socket_node_id: 8,
      total_matches: 0,
    };
    const latestPayload: TimelessSeedSearchResult = {
      jewel_type: 2,
      results: [],
      seeds_scanned: 9,
      socket_node_id: 8,
      total_matches: 0,
    };

    act(() => {
      result.current.search(request);
    });
    expect(result.current.pending).toBe("search");

    act(() => {
      result.current.clear();
    });
    expect(result.current.pending).toBeUndefined();

    act(() => {
      result.current.search(request);
    });
    expect(result.current.pending).toBe("search");

    // Stale first response must neither overwrite result nor clear pending for the second request.
    await act(async () => {
      first.resolve(stalePayload);
      await Promise.resolve();
    });
    expect(result.current.pending).toBe("search");
    expect(result.current.result).toBeUndefined();

    await act(async () => {
      second.resolve(latestPayload);
      await Promise.resolve();
    });
    expect(result.current.pending).toBeUndefined();
    expect(result.current.result).toStrictEqual(latestPayload);
  });
});
