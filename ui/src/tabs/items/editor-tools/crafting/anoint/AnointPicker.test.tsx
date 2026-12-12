// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import type { AnointRankResult, Game, RankAnointsInput } from "../../../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AnointOption } from "./tree-notables";
import { AnointPicker } from "./AnointPicker";
import type { AnointRanking } from "./anoint-rank-settings";
import type { JSX } from "react";
import type { RankAnointsFn } from "./use-anoint-ranking";
import { createDeferred } from "../../../../../testing/test-support";
import { useAnointRankSettings } from "./anoint-rank-settings";
import { useMemo } from "react";

const NOTABLES: readonly AnointOption[] = [
  {
    id: 101,
    name: "Savagery",
    recipe: ["CrimsonOil", "BlackOil", "VioletOil"],
    stats: ["+1 to Maximum Frenzy Charges"],
  },
  {
    id: 104,
    name: "Beef",
    recipe: ["AmberOil", "AmberOil", "VerdantOil"],
    stats: ["+30 to Strength"],
  },
];

function makeResult(overrides: Partial<AnointRankResult> = {}): AnointRankResult {
  return {
    baseline_value: 100_000,
    current_anoint: null,
    entries: [
      {
        delta: 14_200,
        name: "Savagery",
        node_id: 101,
        recipe: ["CrimsonOil", "BlackOil", "VioletOil"],
        relative_delta: 0.142,
        stats: ["+1 to Maximum Frenzy Charges"],
      },
      {
        delta: 3200,
        name: "Beef",
        node_id: 104,
        recipe: ["AmberOil", "VerdantOil", "AzureOil"],
        relative_delta: 0.032,
        stats: ["+30 to Strength"],
      },
    ],
    stat: "combined_dps",
    used_recipe_filter: true,
    ...overrides,
  };
}

const NO_ANOINTS: readonly string[] = [];

type OnChange = (slot: number, notable: string | null) => Promise<boolean>;

function RankedPicker(props: {
  readonly game: Game;
  readonly rank: RankAnointsFn;
  readonly onChange: OnChange;
}): JSX.Element {
  const [settings, setSettings] = useAnointRankSettings();
  const anointRanking = useMemo(
    (): AnointRanking => ({ onSettingsChange: setSettings, rank: props.rank, settings }),
    [props.rank, setSettings, settings],
  );
  return (
    <AnointPicker
      game={props.game}
      anoints={NO_ANOINTS}
      slotCount={1}
      notables={NOTABLES}
      buildRevision={1}
      anointRanking={anointRanking}
      disabled={false}
      onChange={props.onChange}
    />
  );
}

function renderPicker(
  rankAnoints: RankAnointsFn,
  game: Game = "poe1",
): {
  readonly onChange: ReturnType<typeof vi.fn<OnChange>>;
} {
  const onChange = vi.fn<OnChange>().mockResolvedValue(true);
  render(<RankedPicker game={game} rank={rankAnoints} onChange={onChange} />);
  return { onChange };
}

afterEach(() => {
  vi.useRealTimers();
});

describe(AnointPicker, () => {
  it("ranks anoints opt-in and renders oil recipe chips and delta badges", async () => {
    const rankAnoints = vi
      .fn<(input: RankAnointsInput) => Promise<AnointRankResult>>()
      .mockResolvedValueOnce(makeResult());
    renderPicker(rankAnoints);

    expect(rankAnoints).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("checkbox", { name: "Rank anoints by impact" }));
    const list = await screen.findByRole("list", { name: "Ranked anoint options" });
    expect(rankAnoints).toHaveBeenCalledWith({ anoint: 0, query: null, stat: "combined_dps" });
    expect(within(list).getByText("Crimson • Black • Violet")).toBeDefined();
    expect(within(list).getByText("Amber • Verdant • Azure")).toBeDefined();
    expect(within(list).getByText("+14.2k (+14.2%)")).toBeDefined();
  });

  it("switches ranking metric, formats emotion recipes, and applies clicked notable", async () => {
    const rankAnoints = vi
      .fn<(input: RankAnointsInput) => Promise<AnointRankResult>>()
      .mockResolvedValueOnce(makeResult())
      .mockResolvedValueOnce(
        makeResult({
          entries: [
            {
              delta: 360,
              name: "High Alert",
              node_id: 201,
              recipe: ["Paranoia", "Greed", "Envy"],
              relative_delta: 0.09,
              stats: ["25% increased Evasion Rating"],
            },
          ],
          stat: "life",
        }),
      );
    const { onChange } = renderPicker(rankAnoints);

    fireEvent.click(screen.getByRole("checkbox", { name: "Rank anoints by impact" }));
    await screen.findByRole("list", { name: "Ranked anoint options" });

    fireEvent.change(screen.getByLabelText("Anoint rank stat"), { target: { value: "life" } });
    await expect(screen.findByText("Paranoia • Greed • Envy")).resolves.toBeDefined();
    expect(screen.getByText("+360 (+9.0%)")).toBeDefined();

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: /High Alert/u }));
      await Promise.resolve();
    });
    expect(onChange).toHaveBeenCalledWith(0, "High Alert");
  });

  it("debounces query filtering and ignores stale out-of-order responses", async () => {
    vi.useFakeTimers();
    const first = createDeferred<AnointRankResult>();
    const secondResult = makeResult({
      entries: [
        {
          delta: 420,
          name: "Discipline and Training",
          node_id: 102,
          recipe: ["ClearOil", "TealOil", "CrimsonOil"],
          relative_delta: 0.1,
          stats: ["+30 to maximum Life"],
        },
      ],
      stat: "life",
    });
    const rankAnoints = vi
      .fn<(input: RankAnointsInput) => Promise<AnointRankResult>>()
      .mockReturnValueOnce(first.promise)
      .mockResolvedValue(secondResult);
    renderPicker(rankAnoints);

    fireEvent.click(screen.getByRole("checkbox", { name: "Rank anoints by impact" }));
    expect(rankAnoints).toHaveBeenCalledWith({ anoint: 0, query: null, stat: "combined_dps" });

    fireEvent.change(screen.getByLabelText("Search anoint notable"), {
      target: { value: "disc" },
    });
    fireEvent.change(screen.getByLabelText("Search anoint notable"), {
      target: { value: "discipline" },
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });

    expect(rankAnoints).toHaveBeenCalledTimes(2);
    expect(screen.getByText("Discipline and Training")).toBeDefined();

    await act(async () => {
      first.resolve(makeResult());
      await Promise.resolve();
    });
    expect(screen.getByText("Discipline and Training")).toBeDefined();
    expect(screen.queryByText("Savagery")).toBeNull();
  });

  it("surfaces ranking errors inline", async () => {
    const rankAnoints = vi
      .fn<(input: RankAnointsInput) => Promise<AnointRankResult>>()
      .mockRejectedValue(new Error("no passive tree spec"));
    renderPicker(rankAnoints);

    fireEvent.click(screen.getByRole("checkbox", { name: "Rank anoints by impact" }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("no passive tree spec");
  });

  it("keeps the last ranked list of the same stat while a new query loads", async () => {
    vi.useFakeTimers();
    const second = createDeferred<AnointRankResult>();
    const rankAnoints = vi
      .fn<(input: RankAnointsInput) => Promise<AnointRankResult>>()
      .mockResolvedValueOnce(makeResult())
      .mockReturnValueOnce(second.promise);
    renderPicker(rankAnoints);

    fireEvent.click(screen.getByRole("checkbox", { name: "Rank anoints by impact" }));
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.getByText("Savagery")).toBeDefined();

    fireEvent.change(screen.getByLabelText("Search anoint notable"), { target: { value: "be" } });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });
    expect(screen.getByRole("status").textContent).toContain("Ranking anoints");
    expect(screen.getByText("Savagery")).toBeDefined();

    await act(async () => {
      second.resolve(makeResult({ entries: makeResult().entries.slice(1) }));
      await Promise.resolve();
    });
    expect(screen.queryByText("Savagery")).toBeNull();
    expect(screen.getByText("Beef")).toBeDefined();
  });

  it("names the game's recipe ingredient in the search placeholder", () => {
    const rankAnoints = vi.fn<RankAnointsFn>();
    renderPicker(rankAnoints, "poe2");
    expect(screen.getByLabelText("Search anoint notable").getAttribute("placeholder")).toBe(
      "Filter by name, stat, or emotion…",
    );
  });
});
