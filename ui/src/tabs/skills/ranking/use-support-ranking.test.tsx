// Revisions, indexes, and deltas read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  RankSupportGemsInput,
  SupportRankStat,
  SupportRankingResult,
} from "../../../backend/types";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { createDeferred } from "../../../testing/test-support";
import { useSupportRanking } from "./use-support-ranking";

type Rank = (input: RankSupportGemsInput) => Promise<SupportRankingResult>;
type Pending = ReturnType<typeof createDeferred<SupportRankingResult>>;

interface Props {
  readonly buildRevision: number;
  readonly input: RankSupportGemsInput;
}

const DPS_INPUT: RankSupportGemsInput = {
  groupIndex: 0,
  level: null,
  quality: null,
  stat: "combined_dps",
};

function ranking(stat: SupportRankStat, baseline: number): SupportRankingResult {
  return { baseline_value: baseline, entries: [], group_index: 0, stat };
}

/** Renders the hook with a rank function whose responses the test settles in request order. */
function renderRanking(initial: Props): {
  readonly hook: ReturnType<typeof renderHook<ReturnType<typeof useSupportRanking>, Props>>;
  readonly pending: Pending[];
  readonly rank: ReturnType<typeof vi.fn<Rank>>;
} {
  const pending: Pending[] = [];
  const rank = vi.fn<Rank>(async () => {
    const deferred = createDeferred<SupportRankingResult>();
    pending.push(deferred);
    return deferred.promise;
  });
  const hook = renderHook(
    ({ buildRevision, input }: Props) => useSupportRanking({ buildRevision, rank }, input),
    { initialProps: initial },
  );
  return { hook, pending, rank };
}

async function settle(deferred: Pending | undefined, value: SupportRankingResult): Promise<void> {
  await act(async () => {
    deferred?.resolve(value);
    await deferred?.promise;
  });
}

describe(useSupportRanking, () => {
  it("loads the ranking of the request", async () => {
    const { hook, pending, rank } = renderRanking({ buildRevision: 1, input: DPS_INPUT });
    expect(hook.result.current).toStrictEqual({ error: "", loading: true, result: undefined });
    expect(rank).toHaveBeenCalledExactlyOnceWith(DPS_INPUT);

    await settle(pending[0], ranking("combined_dps", 100));
    expect(hook.result.current.loading).toBe(false);
    expect(hook.result.current.result?.baseline_value).toBe(100);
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
    ["level", { buildRevision: 1, input: { ...DPS_INPUT, level: 3 } }],
    ["quality", { buildRevision: 1, input: { ...DPS_INPUT, quality: 20 } }],
  ])("requests again and drops the older response when the %s changes", async (_name, next) => {
    const { hook, pending, rank } = renderRanking({ buildRevision: 1, input: DPS_INPUT });
    hook.rerender(next);
    expect(rank).toHaveBeenCalledTimes(2);

    await settle(pending[0], ranking("combined_dps", 100));
    expect(hook.result.current.result).toBeUndefined();
    await settle(pending[1], ranking("combined_dps", 200));
    expect(hook.result.current.result?.baseline_value).toBe(200);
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
