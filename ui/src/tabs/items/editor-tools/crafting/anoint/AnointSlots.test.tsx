// Null clears an anoint, and slot numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { AnointRankResult, RankAnointsInput } from "../../../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { AnointPicker } from "./AnointPicker";
import type { AnointRanking } from "./anoint-rank-settings";

const ANOINTS = ["Beef", "Charisma"];
const NOTABLES = [{ id: 1, name: "Heavy Buffer", stats: [] }];
const RANK = vi.fn<(input: RankAnointsInput) => Promise<AnointRankResult>>();
const RANKING: AnointRanking = {
  onSettingsChange: vi.fn<() => void>(),
  rank: RANK,
  settings: { enabled: true, stat: "life" },
};

describe("several anoints of one item", () => {
  it("sets and clears each anoint, and offers the next one", async () => {
    const onChange = vi
      .fn<(slot: number, notable: string | null) => Promise<boolean>>()
      .mockResolvedValue(true);
    render(
      <AnointPicker
        game="poe1"
        anoints={ANOINTS}
        slotCount={4}
        notables={NOTABLES}
        disabled={false}
        onChange={onChange}
      />,
    );
    expect(
      screen.getAllByText(/^Anoint \d$/u).map((label) => label.parentElement?.textContent),
    ).toStrictEqual(["Anoint 1BeefSetClear", "Anoint 2CharismaSetClear", "Anoint 3NoneSet"]);

    fireEvent.click(screen.getByRole("button", { name: "Clear anoint 2" }));
    fireEvent.click(screen.getByRole("button", { name: "Set anoint 3" }));
    fireEvent.change(screen.getByLabelText("Search anoint notable"), {
      target: { value: "heavy" },
    });
    fireEvent.click(await screen.findByRole("button", { name: /Heavy Buffer/u }));
    expect(onChange.mock.calls).toStrictEqual([
      [1, null],
      [2, "Heavy Buffer"],
    ]);
  });

  it("ranks the candidates of the chosen anoint", async () => {
    RANK.mockResolvedValue({
      baseline_value: 100,
      current_anoint: "Charisma",
      entries: [],
      stat: "life",
      used_recipe_filter: true,
    });
    render(
      <AnointPicker
        game="poe1"
        anoints={ANOINTS}
        slotCount={4}
        notables={NOTABLES}
        anointRanking={RANKING}
        disabled={false}
        onChange={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
      />,
    );
    await vi.waitFor(() => {
      expect(RANK).toHaveBeenCalledWith({ anoint: 0, query: null, stat: "life" });
    });

    fireEvent.click(screen.getByRole("button", { name: "Set anoint 2" }));
    await vi.waitFor(() => {
      expect(RANK).toHaveBeenLastCalledWith({ anoint: 1, query: null, stat: "life" });
    });
  });
});
