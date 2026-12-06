// Indexes, zero, one, and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { POE2_XML, importBuild, loadData, openTab, renderApp } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { QuestRewards } from "../QuestRewards";
import { createElement } from "react";

describe("config search of the PoE 2 quests", () => {
  it("shows all quests for the Campaign quests legend", async () => {
    await renderApp();
    await loadData("PoE 2");
    await importBuild(POE2_XML);
    openTab("Config");
    fireEvent.change(screen.getByLabelText("Search config options"), {
      target: { value: "campaign" },
    });

    const quests = screen.getByRole("group", { name: "Campaign quests" });
    expect(within(quests).getAllByRole("combobox")).toHaveLength(8);
    expect(screen.queryByText(/No config options match/u)).toBeNull();
  });
});

describe(QuestRewards, () => {
  const MEDALLION = "questAct 2Valley of the TitansMedallion";

  function renderQuests(saved: string): HTMLSelectElement {
    render(
      createElement(QuestRewards, {
        disabled: false,
        onChange: vi.fn<() => Promise<boolean>>().mockResolvedValue(true),
        onRemove: vi.fn<() => Promise<boolean>>().mockResolvedValue(true),
        query: "",
        values: new Map([[MEDALLION, saved]]),
      }),
    );
    return screen.getByLabelText<HTMLSelectElement>(/Medallion/u);
  }

  it("shows an empty saved choice as None without a blank option", () => {
    const medallion = renderQuests("");
    expect(medallion.value).toBe("None");
    expect(
      within(medallion)
        .getAllByRole("option")
        .filter((option) => option.textContent === ""),
    ).toStrictEqual([]);
  });

  it("keeps an unknown saved choice as its own selected option", () => {
    const medallion = renderQuests("Old reward\n\t+1 to Level");
    expect(medallion.value).toBe("Old reward\n\t+1 to Level");
    expect(within(medallion).getByRole("option", { selected: true }).textContent).toBe(
      "Old reward / +1 to Level",
    );
  });
});
