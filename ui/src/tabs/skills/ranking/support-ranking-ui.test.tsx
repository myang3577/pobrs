// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Levels, qualities, and deltas read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { INITIAL_RANK_OPTIONS, formatRelativeDelta, formatSignedDelta } from "./format-rank";
import type { IpcClient, RankSupportGemsInput } from "../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { SupportRankControls } from "./SupportRankControls";
import { mockSupportRanking } from "../../../backend/mock-build/gems";

const DEFAULT_INPUT: RankSupportGemsInput = {
  groupIndex: 0,
  level: null,
  quality: null,
  stat: "combined_dps",
};

function rankedNames(): string[] {
  const list = screen.getByRole("list", { name: "Ranked supports for Main" });
  return within(list)
    .queryAllByRole("button")
    .map((button) => button.firstChild?.nextSibling?.textContent ?? "");
}

/** Opens the gem browser of the demo group and turns ranking on. */
async function openRanking(): Promise<IpcClient> {
  const client = await renderLoadedPoe1();
  openTab("Skills");
  fireEvent.click(screen.getByRole("button", { name: "Browse gems for Main" }));
  fireEvent.click(screen.getByLabelText("Rank supports for Main"));
  await screen.findByText(/^Baseline /u);
  return client;
}

async function expectedNames(client: IpcClient, input: RankSupportGemsInput): Promise<string[]> {
  const ranking = mockSupportRanking(await currentBuild(client), input);
  return ranking.entries.map((entry) => entry.name);
}

describe("support ranking", () => {
  it("lists compatible supports by impact and returns to the gem list when off", async () => {
    const client = await openRanking();
    const expected = await expectedNames(client, DEFAULT_INPUT);
    expect(rankedNames()).toStrictEqual(expected);
    expect(expected).not.toContain("Melee Physical Damage Support");
    expect(screen.queryByRole("list", { name: "Gems for Main" })).toBeNull();

    fireEvent.click(screen.getByLabelText("Rank supports for Main"));
    expect(screen.queryByRole("list", { name: "Ranked supports for Main" })).toBeNull();
    expect(screen.getByRole("list", { name: "Gems for Main" })).toBeInstanceOf(HTMLElement);
  });

  it("shows relative and signed absolute delta badges", async () => {
    const client = await openRanking();
    const { entries } = mockSupportRanking(await currentBuild(client), DEFAULT_INPUT);
    const shown = screen
      .getAllByRole("button", { name: / Lv 5 Q 0 /u })
      .slice(0, 1)
      .map((button) =>
        [...button.querySelectorAll(".stat-delta")].map((badge) => badge.textContent),
      );
    expect(shown).toStrictEqual(
      entries
        .slice(0, 1)
        .map((entry) => [
          formatRelativeDelta(entry.relative_delta),
          formatSignedDelta(entry.delta),
        ]),
    );
  });

  it("requests the selected metric", async () => {
    const client = await openRanking();
    const rank = vi.spyOn(client, "rankSupportGems");
    fireEvent.change(screen.getByLabelText("Rank metric for Main"), { target: { value: "ehp" } });
    await expect(screen.findByText("Baseline Total EHP: 31.3k")).resolves.toBeInstanceOf(
      HTMLElement,
    );
    expect(rank).toHaveBeenLastCalledWith({ ...DEFAULT_INPUT, stat: "ehp" });
    expect(rankedNames()).toStrictEqual(
      await expectedNames(client, { ...DEFAULT_INPUT, stat: "ehp" }),
    );
  });

  it("applies the quick filter chips", async () => {
    await openRanking();
    const awakened = screen.getByRole("button", { name: "Awakened" });
    fireEvent.click(awakened);
    expect(awakened.getAttribute("aria-pressed")).toBe("true");
    expect(rankedNames()).toStrictEqual(["Awakened Added Fire Damage Support"]);
    fireEvent.click(screen.getByRole("button", { name: "Exceptional" }));
    expect(rankedNames()).toStrictEqual(["Enlighten Support"]);
    fireEvent.click(screen.getByRole("button", { name: "Exceptional" }));
    expect(rankedNames()).toHaveLength(4);
  });

  it("applies the search box and the color filter", async () => {
    await openRanking();
    fireEvent.change(screen.getByLabelText("Search gems for Main"), { target: { value: "fire" } });
    expect(rankedNames().toSorted()).toStrictEqual([
      "Added Fire Damage Support",
      "Awakened Added Fire Damage Support",
    ]);
    fireEvent.change(screen.getByLabelText("Search gems for Main"), { target: { value: "" } });
    fireEvent.change(screen.getByLabelText("Gem color for Main"), { target: { value: "dex" } });
    expect(rankedNames()).toStrictEqual(["Faster Attacks Support"]);
  });

  it("adds a ranked support at its evaluated level and quality", async () => {
    const client = await openRanking();
    const rank = vi.spyOn(client, "rankSupportGems");
    const addGem = vi.spyOn(client, "addGem");
    const level = screen.getByLabelText("Ranked gem level for Main");
    fireEvent.change(level, { target: { value: "3" } });
    fireEvent.blur(level);
    const quality = screen.getByLabelText("Ranked gem quality for Main");
    quality.focus();
    fireEvent.change(quality, { target: { value: "45" } });
    fireEvent.keyDown(quality, { key: "Enter" });
    expect(document.activeElement).toBe(quality);
    expect(quality).toHaveProperty("value", "30");
    await screen.findAllByRole("button", { name: /Lv 3 Q 30/u });
    expect(rank).toHaveBeenLastCalledWith({ ...DEFAULT_INPUT, level: 3, quality: 30 });

    fireEvent.click(screen.getByRole("button", { name: /^Faster Attacks Support/u }));
    await vi.waitFor(() => {
      expect(addGem).toHaveBeenCalledExactlyOnceWith({
        gemId: "Gems/FasterAttacksSupportSupport",
        groupIndex: 0,
        level: 3,
        nameSpec: "Faster Attacks Support",
        quality: 30,
        skillId: "FasterAttacksSupportSupport",
      });
    });
    await vi.waitFor(() => {
      expect(rankedNames()).not.toContain("Faster Attacks Support");
    });
  });

  it("keeps focus, clamps overrides, and commits once on Enter then blur", async () => {
    const client = await openRanking();
    const rank = vi.spyOn(client, "rankSupportGems");
    const level = screen.getByLabelText("Ranked gem level for Main");
    level.focus();
    fireEvent.change(level, { target: { value: "2" } });
    fireEvent.change(level, { target: { value: "99" } });
    expect(rank).not.toHaveBeenCalled();

    fireEvent.keyDown(level, { key: "Enter" });
    expect(screen.getByLabelText("Ranked gem level for Main")).toBe(level);
    expect(document.activeElement).toBe(level);
    expect(level).toHaveProperty("value", "40");
    fireEvent.blur(level);
    await screen.findAllByRole("button", { name: /Lv 40 Q 0/u });
    expect(rank).toHaveBeenCalledExactlyOnceWith({ ...DEFAULT_INPUT, level: 40 });
  });

  it("adds a ranked support once on a same-frame double click", async () => {
    const client = await openRanking();
    const addGem = vi.spyOn(client, "addGem");
    const row = screen.getByRole("button", { name: /^Faster Attacks Support/u });
    act(() => {
      row.click();
      row.click();
    });
    expect(row).toHaveProperty("disabled", true);
    await vi.waitFor(() => {
      expect(rankedNames()).not.toContain("Faster Attacks Support");
    });
    expect(addGem).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ nameSpec: "Faster Attacks Support" }),
    );
  });

  it("locks the gem kind to supports while ranking", async () => {
    await openRanking();
    const kind = screen.getByLabelText("Gem kind for Main");
    expect(kind).toHaveProperty("disabled", true);
    expect(kind).toHaveProperty("value", "support");
    fireEvent.click(screen.getByLabelText("Rank supports for Main"));
    expect(kind).toHaveProperty("disabled", false);
  });

  it("shows why a ranking failed", async () => {
    const client = await renderLoadedPoe1();
    vi.spyOn(client, "rankSupportGems").mockRejectedValue(new Error("skill group 0 not found"));
    openTab("Skills");
    fireEvent.click(screen.getByRole("button", { name: "Browse gems for Main" }));
    fireEvent.click(screen.getByLabelText("Rank supports for Main"));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("Ranking failed: skill group 0 not found");
  });

  it("offers the Lineage chip for PoE 2", () => {
    render(
      <SupportRankControls
        game="poe2"
        groupTitle="Main"
        options={{ ...INITIAL_RANK_OPTIONS, enabled: true }}
        onChange={vi.fn<() => void>()}
      />,
    );
    expect(screen.getByRole("button", { name: "Lineage" })).toBeInstanceOf(HTMLElement);
    expect(screen.queryByRole("button", { name: "Awakened" })).toBeNull();
  });
});
