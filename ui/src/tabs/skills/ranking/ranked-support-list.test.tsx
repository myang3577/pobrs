// Ranks, deltas, and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { INITIAL_RANK_OPTIONS, filterRanked } from "./format-rank";
import type { SupportRankEntry, SupportRankingResult } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import type { RankSupportGems } from "./format-rank";
import { RankedSupportList } from "./RankedSupportList";

function rankEntry(index: number, tags: readonly string[] = []): SupportRankEntry {
  return {
    color: "str",
    delta: 100 - index,
    gem_id: `Gems/Support${index}`,
    level: 20,
    name: `Support ${index}`,
    quality: 0,
    relative_delta: 0,
    skill_id: `Support${index}`,
    tags,
  };
}

/** Renders a ranked list whose ranking is `result`. */
async function renderList(result: SupportRankingResult): Promise<void> {
  render(
    <RankedSupportList
      ranker={{
        buildRevision: 1,
        game: "poe1",
        rank: vi.fn<RankSupportGems>().mockResolvedValue(result),
      }}
      groupIndex={0}
      groupTitle="Main"
      options={{ ...INITIAL_RANK_OPTIONS, enabled: true }}
      filter={{ color: "all", kind: "all", query: "" }}
      adding={false}
      onAdd={vi.fn<() => void>()}
    />,
  );
  await screen.findByText(/^Baseline /u);
}

describe("ranked support list", () => {
  it("omits the relative badge without a positive baseline", async () => {
    const entry = { ...rankEntry(0), delta: 1200 };
    await renderList({ baseline_value: 0, entries: [entry], group_index: 0, stat: "combined_dps" });
    const row = screen.getByRole("button", { name: /^Support 0/u });
    const badges = [...row.querySelectorAll(".stat-delta")].map((badge) => badge.textContent);
    expect(badges).toStrictEqual(["+1.2k"]);
  });

  it("tells when it shows only the first 100 supports", async () => {
    const entries = Array.from({ length: 120 }, (_entry, index) => rankEntry(index));
    await renderList({ baseline_value: 10, entries, group_index: 0, stat: "combined_dps" });
    const list = screen.getByRole("list", { name: "Ranked supports for Main" });
    expect(within(list).getAllByRole("button")).toHaveLength(100);
    expect(screen.getByText("Showing 100 of 120 supports. Refine the search.")).toBeInstanceOf(
      HTMLElement,
    );
  });

  it("ignores a quick filter chip of the other game", () => {
    const entries = [rankEntry(0, ["lineage"]), rankEntry(1)];
    const filter = { color: "all", kind: "all", query: "" } as const;
    function names(game: "poe1" | "poe2"): string[] {
      return filterRanked(entries, filter, { game, special: "lineage" }).map((entry) => entry.name);
    }
    expect([names("poe1"), names("poe2")]).toStrictEqual([
      ["Support 0", "Support 1"],
      ["Support 0"],
    ]);
  });
});
