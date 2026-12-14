// Revisions, indexes, and deltas read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemRankStat, GemRankingResult, RankGemsInput } from "../../../backend/types";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { createDeferred } from "../../../testing/test-support";
import { useGemRanking } from "./use-gem-ranking";

type Rank = (input: RankGemsInput) => Promise<GemRankingResult>;
type Pending = ReturnType<typeof createDeferred<GemRankingResult>>;

interface Props {
  readonly buildRevision: number;
  readonly input: RankGemsInput | undefined;
}

const DPS_INPUT: RankGemsInput = { gemIndex: 1, groupIndex: 0, stat: "combined_dps" };

/** A ranking with one gem, whose delta tells the responses apart. */
function ranking(stat: GemRankStat, delta: number): GemRankingResult {
  const entry = { delta, gem_id: "Gems/Controlled", is_support: true, name: "Controlled" };
  return { entries: [entry], gem_index: 1, group_index: 0, stat };
}

/** Renders the hook with a rank function whose responses the test settles in request order. */
function renderRanking(initial: Props): {
  readonly hook: ReturnType<typeof renderHook<ReturnType<typeof useGemRanking>, Props>>;
  readonly pending: Pending[];
  readonly rank: ReturnType<typeof vi.fn<Rank>>;
} {
  const pending: Pending[] = [];
  const rank = vi.fn<Rank>(async () => {
    const deferred = createDeferred<GemRankingResult>();
    pending.push(deferred);
    return deferred.promise;
  });
  const hook = renderHook(
    ({ buildRevision, input }: Props) => useGemRanking({ buildRevision, rank }, input),
    { initialProps: initial },
  );
  return { hook, pending, rank };
}

async function settle(deferred: Pending | undefined, value: GemRankingResult): Promise<void> {
  await act(async () => {
    deferred?.resolve(value);
    await deferred?.promise;
  });
}

describe(useGemRanking, () => {
  it("loads the ranking of the request", async () => {
    const { hook, pending, rank } = renderRanking({ buildRevision: 1, input: DPS_INPUT });
    expect(hook.result.current).toStrictEqual({ error: "", loading: true, result: undefined });
    expect(rank).toHaveBeenCalledExactlyOnceWith(DPS_INPUT);

    await settle(pending[0], ranking("combined_dps", 100));
    expect(hook.result.current.loading).toBe(false);
    expect(hook.result.current.result?.entries[0]?.delta).toBe(100);
  });

  it("drops the response of an older stat", async () => {
    const { hook, pending, rank } = renderRanking({ buildRevision: 1, input: DPS_INPUT });
    hook.rerender({ buildRevision: 1, input: { ...DPS_INPUT, stat: "ehp" } });
    expect(rank).toHaveBeenLastCalledWith({ ...DPS_INPUT, stat: "ehp" });

    await settle(pending[0], ranking("combined_dps", 100));
    expect(hook.result.current).toStrictEqual({ error: "", loading: true, result: undefined });
    await settle(pending[1], ranking("ehp", 5000));
    expect(hook.result.current.result?.stat).toBe("ehp");
  });

  it.each([
    ["build revision", { buildRevision: 2, input: DPS_INPUT }],
    ["group", { buildRevision: 1, input: { ...DPS_INPUT, groupIndex: 1 } }],
    ["gem slot", { buildRevision: 1, input: { ...DPS_INPUT, gemIndex: 0 } }],
  ])("requests again and drops the older response when the %s changes", async (_name, next) => {
    const { hook, pending, rank } = renderRanking({ buildRevision: 1, input: DPS_INPUT });
    hook.rerender(next);
    expect(rank).toHaveBeenCalledTimes(2);

    await settle(pending[0], ranking("combined_dps", 100));
    expect(hook.result.current.result).toBeUndefined();
    await settle(pending[1], ranking("combined_dps", 200));
    expect(hook.result.current.result?.entries[0]?.delta).toBe(200);
  });

  it("requests nothing without a request", async () => {
    const { hook, pending, rank } = renderRanking({ buildRevision: 1, input: undefined });
    expect(hook.result.current).toStrictEqual({ error: "", loading: false, result: undefined });
    expect(rank).not.toHaveBeenCalled();

    hook.rerender({ buildRevision: 1, input: DPS_INPUT });
    expect(rank).toHaveBeenCalledExactlyOnceWith(DPS_INPUT);
    await settle(pending[0], ranking("combined_dps", 100));
    expect(hook.result.current.result?.entries[0]?.delta).toBe(100);
  });

  it("reports a failed request", async () => {
    const { hook, pending } = renderRanking({ buildRevision: 1, input: DPS_INPUT });
    await act(async () => {
      pending[0]?.reject(new Error("skill group 0 not found"));
      await expect(pending[0]?.promise).rejects.toThrow("skill group 0 not found");
    });
    expect(hook.result.current).toStrictEqual({
      error: "skill group 0 not found",
      loading: false,
      result: undefined,
    });
  });

  it("ignores a response that settles after the ranking unmounts", async () => {
    const { hook, pending } = renderRanking({ buildRevision: 1, input: DPS_INPUT });
    const before = hook.result.current;
    hook.unmount();

    await settle(pending[0], ranking("combined_dps", 100));
    expect(hook.result.current).toBe(before);
    expect(before).toStrictEqual({ error: "", loading: true, result: undefined });
  });
});
