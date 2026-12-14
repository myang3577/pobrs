// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

// Props and choices are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { MonsterOption, SkillChoices } from "../../backend/types/skill-choices";
import {
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  renderApp,
} from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";
import type { MonsterFilter } from "./monster-filter";
import { SkillChoiceControls } from "./SkillChoiceControls";
import { filterMonsters } from "./monster-filter";

const NO_CHOICES: SkillChoices = {
  mines: null,
  minion: null,
  part: 1,
  parts: [],
  stages: null,
  stat_set: 1,
  stat_sets: [],
};

function optionTexts(label: string): readonly (string | null)[] {
  const select = screen.getByLabelText<HTMLSelectElement>(label);
  return [...select.options].map((option) => option.textContent);
}

function choose(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function renderControls(choices: SkillChoices): ReturnType<typeof vi.fn> {
  const onChange = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <SkillChoiceControls
      choices={choices}
      name="Main skill"
      showLabels={false}
      onChange={onChange}
    />,
  );
  return onChange;
}

describe("skill choice controls", () => {
  it("shows no controls for a skill without choices", () => {
    renderControls(NO_CHOICES);
    expect(screen.queryByRole("combobox")).toBeNull();
    expect(screen.queryByRole("spinbutton")).toBeNull();
  });

  it("selects the part, the stat set, the stages, and the mines", async () => {
    const onChange = renderControls({
      ...NO_CHOICES,
      mines: 0,
      parts: ["Arrow", "Explosion"],
      stages: 3,
      stat_sets: ["Hit", "Burn"],
    });
    expect(optionTexts("Main skill part")).toStrictEqual(["Arrow", "Explosion"]);
    choose("Main skill part", "2");
    choose("Main skill stat set", "2");
    const mines = screen.getByLabelText<HTMLInputElement>("Main skill active mines");
    expect(mines.value).toBe("");
    fireEvent.change(mines, { target: { value: "5" } });
    fireEvent.blur(mines);
    const stages = screen.getByLabelText<HTMLInputElement>("Main skill stages");
    expect(stages.value).toBe("3");
    fireEvent.change(stages, { target: { value: "" } });
    fireEvent.blur(stages);
    await waitFor(() => {
      expect(onChange.mock.calls.map(([update]: unknown[]) => update)).toStrictEqual([
        { skill_part: 2 },
        { stat_set: 2 },
        { mines: 5 },
        { stages: null },
      ]);
    });
  });

  it("has the order and the labels of upstream's sidebar", () => {
    renderControls({
      ...NO_CHOICES,
      mines: 0,
      parts: ["Arrow", "Explosion"],
      stages: 3,
      stat_sets: ["Hit"],
    });
    const lists = screen.getAllByRole("combobox").map((list) => list.getAttribute("aria-label"));
    expect(lists).toStrictEqual(["Main skill stat set", "Main skill part"]);
    // One stat set is no choice, and the lists have no visible labels.
    expect(screen.getByLabelText<HTMLSelectElement>("Main skill stat set").disabled).toBe(true);
    expect(screen.getByText("Stat Set").className).toBe("visually-hidden");
    expect(screen.getByText("Stages:")).toBeDefined();
    expect(screen.getByText("Active Mines:")).toBeDefined();
  });

  it("shows a minion list of one option and a minion skill of one skill disabled", () => {
    renderControls({
      ...NO_CHOICES,
      minion: {
        options: [],
        selected: null,
        skill: 1,
        skills: ["Bite"],
        source: "spectres",
        stat_set: 1,
        stat_sets: ["Bite"],
      },
    });
    expect(optionTexts("Main skill minion")).toStrictEqual(["<No spectres in build>"]);
    for (const list of ["minion", "minion skill", "minion stat set"]) {
      expect(screen.getByLabelText<HTMLSelectElement>(`Main skill ${list}`).disabled).toBe(true);
    }
  });

  it("selects the minion, its skill, and the stat set of the skill", () => {
    const onChange = renderControls({
      ...NO_CHOICES,
      minion: {
        options: [
          { id: "Wolf", name: "Great Wolf" },
          { id: "Bear", name: "Great Bear" },
        ],
        selected: "Bear",
        skill: 2,
        skills: ["Bite", "Roar"],
        source: "skill",
        stat_set: 1,
        stat_sets: ["Roar", "Aftershock"],
      },
    });
    expect(screen.getByLabelText<HTMLSelectElement>("Main skill minion").value).toBe("Bear");
    choose("Main skill minion", "Wolf");
    choose("Main skill minion skill", "1");
    choose("Main skill minion stat set", "2");
    expect(onChange.mock.calls).toStrictEqual([
      [{ minion: "Wolf" }],
      [{ minion_skill: 1 }],
      [{ minion_stat_set: 2 }],
    ]);
  });

  it("selects the item set of a minion that wears one", () => {
    const onChange = renderControls({
      ...NO_CHOICES,
      minion: {
        options: [
          { id: "1", name: "Default Item Set" },
          { id: "4", name: "Guardian" },
        ],
        selected: "1",
        skill: 1,
        skills: ["Slam"],
        source: "item_sets",
        stat_set: 1,
        stat_sets: [],
      },
    });
    choose("Main skill minion", "4");
    expect(onChange).toHaveBeenCalledWith({ minion_item_set: 4 });
    // Upstream shows the list of one minion skill, disabled.
    expect(screen.getByLabelText<HTMLSelectElement>("Main skill minion skill").disabled).toBe(true);
  });
});

async function renderLoadedPoe2(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 2");
  await importBuild(POE2_XML);
  return client;
}

/** Opens the spectre library and adds a monster to its draft. */
async function addCinderWolf(): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("button", { name: "Manage Spectres..." }));
  const dialog = await screen.findByRole("dialog", { name: "Spectre Library" });
  fireEvent.click(await within(dialog).findByRole("button", { name: "Add Cinder Wolf" }));
  return dialog;
}

describe("monster library", () => {
  it("adds and removes the spectres of the build in one edit", async () => {
    const client = await renderLoadedPoe2();
    expect(optionTexts("Main skill minion")).toStrictEqual(["<No spectres in build>"]);

    const dialog = within(await addCinderWolf());
    // Only recommended monsters show at first.
    expect(dialog.queryByRole("button", { name: "Add Bone Stalker" })).toBeNull();
    fireEvent.click(dialog.getByRole("checkbox", { name: "Show All" }));
    fireEvent.click(dialog.getByRole("button", { name: "Add Bone Stalker" }));
    fireEvent.click(dialog.getByRole("button", { name: "Add Ember Priest" }));
    fireEvent.click(dialog.getByRole("button", { name: "Remove Cinder Wolf" }));
    fireEvent.click(dialog.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(optionTexts("Main skill minion")).toStrictEqual(["Bone Stalker", "Ember Priest"]);
    });
    const saved = await currentBuild(client);
    expect(saved.spectres).toHaveLength(2);
    const undone = await client.undoBuild();
    expect(undone.spectres).toHaveLength(0);
  });

  it("keeps the chosen monsters after a failed save, so that the user can save again", async () => {
    const client = await renderLoadedPoe2();
    const save = vi
      .spyOn(client, "setMonsterLibrary")
      .mockRejectedValueOnce(new Error("the save failed"));

    const dialog = within(await addCinderWolf());
    fireEvent.click(dialog.getByRole("button", { name: "Save" }));
    await expect(dialog.findByText("the save failed")).resolves.toHaveProperty("role", "alert");
    expect(dialog.getByRole("button", { name: "Remove Cinder Wolf" })).toBeDefined();

    fireEvent.click(dialog.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(save).toHaveBeenCalledTimes(2);
    expect(optionTexts("Main skill minion")).toStrictEqual(["Cinder Wolf"]);
  });

  it("filters by name, area, category, and corpse", () => {
    const wolf: MonsterOption = {
      category: "Beast",
      chaos_resist: 0,
      cold_resist: 0,
      fire_resist: 0,
      id: "wolf",
      itemised_corpse: true,
      lightning_resist: 0,
      name: "Great Wolf",
      recommended: true,
      reservation: null,
      spawn_locations: ["The Den"],
    };
    const ghost: MonsterOption = {
      ...wolf,
      category: "Undead",
      id: "ghost",
      itemised_corpse: false,
      name: "Ghost",
      spawn_locations: ["The Crypt"],
    };
    const all = { category: "all", corpsesOnly: false, query: "", showAll: true } as const;
    function ids(filter: MonsterFilter): readonly string[] {
      return filterMonsters([wolf, ghost], filter).map((monster) => monster.id);
    }
    expect(ids(all)).toStrictEqual(["wolf", "ghost"]);
    expect(ids({ ...all, query: "crypt" })).toStrictEqual(["ghost"]);
    expect(ids({ ...all, category: "Beast" })).toStrictEqual(["wolf"]);
    expect(ids({ ...all, corpsesOnly: true })).toStrictEqual(["wolf"]);
  });
});
