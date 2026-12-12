// Ranks, deltas, and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type { GemRankEntry, GemRankingResult } from "../../../backend/types";
import { INITIAL_RANK_OPTIONS, filterRanked } from "./format-rank";
import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import { NEW_TAB_GEM_OPTIONS } from "../options/gem-option-choices";
import type { RankGems } from "./format-rank";
import { RankedGemList } from "./RankedGemList";

function rankEntry(index: number, tags: readonly string[] = []): GemRankEntry {
  return {
    color: "str",
    delta: 100 - index,
    gem_id: `Gems/Support${index}`,
    is_support: true,
    level: 20,
    listing: "listed",
    name: `Support ${index}`,
    quality: 0,
    relative_delta: 0,
    skill_id: `Support${index}`,
    tags,
  };
}

/** Renders a ranked list whose ranking is `result`. */
async function renderList(result: GemRankingResult): Promise<void> {
  render(
    <RankedGemList
      ranker={{
        buildRevision: 1,
        game: "poe1",
        rank: vi.fn<RankGems>().mockResolvedValue(result),
        visibility: { characterLevel: 1, options: NEW_TAB_GEM_OPTIONS },
      }}
      groupIndex={0}
      groupTitle="Main"
      field="CombinedDPS"
      options={INITIAL_RANK_OPTIONS}
      filter={{ color: "all", kind: "all", query: "" }}
      hidden={new Set()}
      adding={false}
      onAdd={vi.fn<() => void>()}
    />,
  );
  await screen.findByText(/^Baseline /u);
}

function badgeSpecs(prefix: string): (readonly [string | undefined, string])[] {
  const row = screen.getByRole("button", { name: new RegExp(`^${prefix}`, "u") });
  return [...row.querySelectorAll<HTMLElement>(".stat-delta")].map((badge) => [
    badge.dataset["direction"],
    badge.textContent,
  ]);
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
    const list = screen.getByRole("list", { name: "Ranked gems for Main" });
    expect(within(list).getAllByRole("button")).toHaveLength(100);
    expect(screen.getByText("Showing 100 of 120 gems. Refine the search.")).toBeInstanceOf(
      HTMLElement,
    );
  });

  it("renders neutral badges when tiny negative deltas round to zero", async () => {
    const entries = [
      { ...rankEntry(0), delta: -100, relative_delta: -0.0001 },
      { ...rankEntry(1), delta: -0.04, relative_delta: -0.0001 },
    ];
    await renderList({
      baseline_value: 1_000_000,
      entries,
      group_index: 0,
      stat: "combined_dps",
    });
    expect(badgeSpecs("Support 0")).toStrictEqual([
      ["neutral", "0.0%"],
      ["negative", "-100"],
    ]);
    expect(badgeSpecs("Support 1")).toStrictEqual([
      ["neutral", "0.0%"],
      ["neutral", "0"],
    ]);
  });

  it("ignores a quick filter chip of the other game", () => {
    const entries = [rankEntry(0, ["lineage"]), rankEntry(1)];
    const filter = { color: "all", kind: "all", query: "" } as const;
    function names(game: "poe1" | "poe2"): string[] {
      const chip = { game, hidden: new Set<string>(), special: "lineage" } as const;
      return filterRanked(entries, filter, chip).map((entry) => entry.name);
    }
    expect([names("poe1"), names("poe2")]).toStrictEqual([
      ["Support 0", "Support 1"],
      ["Support 0"],
    ]);
  });

  it("leaves out the gems that the Gem Options hide", () => {
    const entries = [rankEntry(0), rankEntry(1)];
    const filter = { color: "all", kind: "all", query: "" } as const;
    const chip = { game: "poe1", hidden: new Set(["Gems/Support0"]), special: undefined } as const;
    expect(filterRanked(entries, filter, chip).map((entry) => entry.name)).toStrictEqual([
      "Support 1",
    ]);
  });
});
