// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props and choices are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ALL_CATEGORIES, INITIAL_MONSTER_FILTER, filterMonsters } from "./monster-filter";
import {
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  renderApp,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";
import type { MonsterFilter } from "./monster-filter";
import type { MonsterLibraryCatalog } from "../../../backend/types/skill-choices";
import { MonsterLibraryModal } from "./MonsterLibraryModal";
import { computeMonsterStats } from "./monster-stats";
import { makeMonster } from "./monster-test-fixtures";

const EMPTY_IDS: readonly string[] = [];

function minionSelectLabels(): readonly (string | null)[] {
  const control = screen.getByLabelText<HTMLSelectElement>("Main skill minion");
  return Array.from(control.options, (opt) => opt.textContent);
}

function textOf(element: HTMLElement): string {
  return element.textContent ?? "";
}

async function noopSave(): Promise<undefined> {
  await Promise.resolve();
}

async function renderLoadedPoe2(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 2");
  await importBuild(POE2_XML);
  return client;
}

/** Opens the spectre library and adds Cinder Wolf to its draft. */
async function addCinderWolf(): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("button", { name: "Manage Spectres..." }));
  const dialog = await screen.findByRole("dialog", { name: "Spectre Library" });
  const available = within(dialog).getByRole("list", { name: "Available monsters" });
  fireEvent.click(await within(available).findByRole("button", { name: "Cinder Wolf" }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
  return dialog;
}

describe("monster library", () => {
  it("adds and removes spectres in one edit and updates Minion Stats by Gem Level", async () => {
    const client = await renderLoadedPoe2();
    const dialog = within(await addCinderWolf());
    const available = dialog.getByRole("list", { name: "Available monsters" });
    const inBuild = dialog.getByRole("list", { name: "Monsters in build" });

    expect({
      addDisabled: dialog.getByRole<HTMLButtonElement>("button", { name: "Add" }).disabled,
      boneHidden: within(available).queryByRole("button", { name: "Bone Stalker" }) === null,
    }).toStrictEqual({ addDisabled: true, boneHidden: true });

    const statsPanel = dialog.getByRole("region", { name: "Minion Stats" });
    const statsAt20 = textOf(statsPanel);
    fireEvent.change(dialog.getByLabelText("Gem Level"), { target: { value: "30" } });
    expect({
      changed: textOf(statsPanel) !== statsAt20,
      hasName: statsAt20.includes("Cinder Wolf"),
      hasSpawn: statsAt20.includes("The Den (Act 1)"),
    }).toStrictEqual({ changed: true, hasName: true, hasSpawn: true });

    fireEvent.click(dialog.getByRole("checkbox", { name: "Show All Spectres:" }));
    fireEvent.doubleClick(within(available).getByRole("button", { name: "Bone Stalker" }));
    fireEvent.doubleClick(within(available).getByRole("button", { name: "Ember Priest" }));
    fireEvent.click(within(inBuild).getByRole("button", { name: "Cinder Wolf" }));
    fireEvent.click(dialog.getByRole("button", { name: "Remove" }));
    fireEvent.click(dialog.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(minionSelectLabels()).toStrictEqual(["Bone Stalker", "Ember Priest"]);
    });
    const saved = await currentBuild(client);
    const undone = await client.undoBuild();
    expect([saved.spectres.length, undone.spectres.length]).toStrictEqual([2, 0]);
  });

  it("lets the user clear Gem Level and type a new level of up to three digits", async () => {
    await renderLoadedPoe2();
    const dialog = within(await addCinderWolf());
    const statsPanel = dialog.getByRole("region", { name: "Minion Stats" });
    const gemLevel = dialog.getByLabelText<HTMLInputElement>("Gem Level");
    const statsAt20 = textOf(statsPanel);

    fireEvent.change(gemLevel, { target: { value: "" } });
    expect(gemLevel.value).toBe("");
    fireEvent.change(gemLevel, { target: { value: "8" } });
    expect(gemLevel.value).toBe("8");
    const statsAt8 = textOf(statsPanel);
    fireEvent.change(gemLevel, { target: { value: "2x01" } });
    expect(gemLevel.value).toBe("201");
    fireEvent.change(gemLevel, { target: { value: "20" } });
    expect([statsAt8 === statsAt20, textOf(statsPanel)]).toStrictEqual([false, statsAt20]);
  });

  it("keeps the chosen monsters after a failed save, so that the user can save again", async () => {
    const client = await renderLoadedPoe2();
    const save = vi
      .spyOn(client, "setMonsterLibrary")
      .mockRejectedValueOnce(new Error("the save failed"));

    const dialog = within(await addCinderWolf());
    fireEvent.click(dialog.getByRole("button", { name: "Save" }));
    await expect(dialog.findByText("the save failed")).resolves.toHaveProperty("role", "alert");
    const inBuild = dialog.getByRole("list", { name: "Monsters in build" });
    expect(within(inBuild).getByRole("button", { name: "Cinder Wolf" })).toBeDefined();

    fireEvent.click(dialog.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(save).toHaveBeenCalledTimes(2);
    expect(minionSelectLabels()).toStrictEqual(["Cinder Wolf"]);
  });

  it("supports multi-select categories, search mode, Corpse Only, and PoE 1 stats", async () => {
    const wolf = makeMonster({
      base_movement_speed: 40,
      block_chance: 20,
      category: "Beast",
      energy_shield: 0.5,
      id: "wolf",
      itemised_corpse: true,
      name: "Great Wolf",
      skill_names: ["Bite"],
      spawn_locations: ["The Den"],
      spell_block_chance: 10,
    });
    const ghost = makeMonster({
      category: "Undead",
      id: "ghost",
      itemised_corpse: false,
      life: 3,
      name: "Ghost",
      skill_names: ["Frost Bolt"],
      spawn_locations: ["The Crypt"],
    });
    const catalog: MonsterLibraryCatalog = {
      es_ratio: 40,
      level_tables: Array.from({ length: 40 }, (_unused, index) => ({
        armour: (index + 1) * 10,
        evasion: (index + 1) * 20,
        life: (index + 1) * 100,
      })),
      monsters: [ghost, wolf],
    };
    const listMonsters = vi.fn<IpcClient["listMonsters"]>().mockResolvedValue(catalog);
    const onSave = vi.fn<() => Promise<string | undefined>>(noopSave);

    render(
      <MonsterLibraryModal
        game="poe1"
        library="spectres"
        ids={EMPTY_IDS}
        listMonsters={listMonsters}
        onSave={onSave}
        onClose={vi.fn<() => void>()}
      />,
    );
    const dialog = within(screen.getByRole("dialog", { name: "Spectre Library" }));
    const available = dialog.getByRole("list", { name: "Available monsters" });
    await within(available).findByRole("button", { name: "Great Wolf" });

    fireEvent.click(dialog.getByRole("checkbox", { name: "Beast" }));
    expect(
      within(available)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toStrictEqual(["Ghost"]);
    fireEvent.click(dialog.getByRole("checkbox", { name: "Beast" }));

    fireEvent.change(dialog.getByLabelText("Search mode"), { target: { value: "skills" } });
    fireEvent.change(dialog.getByRole("searchbox", { name: "Search monsters" }), {
      target: { value: "frost" },
    });
    expect(
      within(available)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toStrictEqual(["Ghost"]);

    fireEvent.change(dialog.getByRole("searchbox", { name: "Search monsters" }), {
      target: { value: "" },
    });
    fireEvent.click(dialog.getByRole("checkbox", { name: "Corpse Only:" }));
    expect(
      within(available)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toStrictEqual(["Great Wolf"]);

    // Level 20 PoE 1 stats: life = 2000 * 2 = 4000, ES = 4000 * 0.5 * 0.4 = 800.
    fireEvent.click(within(available).getByRole("button", { name: "Great Wolf" }));
    const panelText = textOf(dialog.getByRole("region", { name: "Minion Stats" }));
    expect(["4000", "800", "20% / 10%", "4 m/s"].every((token) => panelText.includes(token))).toBe(
      true,
    );
  });

  it("filters and sorts by name, skill, categories, corpse, and life", () => {
    const wolf = makeMonster({
      category: "Beast",
      id: "wolf",
      itemised_corpse: true,
      life: 1.5,
      name: "Great Wolf",
      skill_names: ["Bite"],
    });
    const ghost = makeMonster({
      category: "Undead",
      id: "ghost",
      itemised_corpse: false,
      life: 3,
      name: "Ghost",
      skill_names: ["Frost Bolt"],
    });
    const all: MonsterFilter = { ...INITIAL_MONSTER_FILTER, showAll: true };
    function ids(filter: MonsterFilter): readonly string[] {
      return filterMonsters([wolf, ghost], filter).map((monster) => monster.id);
    }
    expect({
      all: ids(all),
      byLife: ids({ ...all, sortMode: "life" }),
      bySkill: ids({ ...all, query: "frost", searchMode: "skills" }),
      corpse: ids({ ...all, corpsesOnly: true }),
      noUndead: ids({ ...all, categories: { ...ALL_CATEGORIES, Undead: false } }),
    }).toStrictEqual({
      all: ["ghost", "wolf"],
      byLife: ["ghost", "wolf"],
      bySkill: ["ghost"],
      corpse: ["wolf"],
      noUndead: ["wolf"],
    });

    const poe2Stats = computeMonsterStats(
      makeMonster({ armour: 0.5, energy_shield: 0.25, life: 2 }),
      {
        catalog: { es_ratio: 100, level_tables: [{ armour: 100, evasion: 50, life: 1000 }] },
        game: "poe2",
        gemLevel: 1,
      },
    );
    expect([poe2Stats.life, poe2Stats.energyShield, poe2Stats.armour]).toStrictEqual([
      1500, 500, 150,
    ]);
  });
});
