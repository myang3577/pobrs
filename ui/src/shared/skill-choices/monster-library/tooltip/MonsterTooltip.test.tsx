// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, unicorn/no-null */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../../backend/types";
import type { MonsterLibraryCatalog } from "../../../../backend/types/skill-choices";
import { MonsterLibraryModal } from "../MonsterLibraryModal";
import { makeMonster } from "../monster-test-fixtures";

const BOAR_IDS: readonly string[] = ["boar"];

async function noopSave(): Promise<undefined> {
  await Promise.resolve();
}

describe("monster tooltip", () => {
  it("shows the upstream monster tooltip on hover and focus of a row in either list", async () => {
    const boar = makeMonster({
      armour: 0.5,
      attack_time: 0.8,
      base_movement_speed: 35,
      category: "Beast",
      cold_resist: 20,
      companion_reservation: 40,
      damage: 1.25,
      energy_shield: 0.25,
      evasion: null,
      fire_resist: 30,
      id: "boar",
      life: 2,
      name: "Bristle Boar",
      skill_names: ["Bite", "Roar"],
      spawn_locations: ["The Grelwood (Act 1)", "Mud Burrow (Map)"],
      spectre_reservation: 50,
    });
    const catalog: MonsterLibraryCatalog = {
      es_ratio: 100,
      level_tables: [{ armour: 100, evasion: 50, life: 1000 }],
      monsters: [boar],
    };
    render(
      <MonsterLibraryModal
        game="poe2"
        library="beasts"
        ids={BOAR_IDS}
        listMonsters={vi.fn<IpcClient["listMonsters"]>().mockResolvedValue(catalog)}
        onSave={vi.fn<() => Promise<string | undefined>>(noopSave)}
        onClose={vi.fn<() => void>()}
      />,
    );
    const dialog = within(screen.getByRole("dialog", { name: "Beast Library" }));
    const available = dialog.getByRole("list", { name: "Available monsters" });
    const availableRow = await within(available).findByRole("button", { name: "Bristle Boar" });
    expect(screen.queryByRole("tooltip")).toBeNull();

    fireEvent.mouseEnter(availableRow);
    const lines = [...screen.getByRole("tooltip").children].map((line) => line.textContent);
    expect(lines).toStrictEqual([
      "Bristle Boar",
      "",
      "Spectre Reservation: 50",
      "Companion Reservation: 40%",
      "Category: Beast",
      "Life Multiplier: x2.00",
      "Energy Shield: 25% of base Life",
      "Armour Multiplier: x1.50",
      "Resistances: 30 / 20 / 0 / 0",
      "Base Damage: x1.25",
      "Base Attack Speed: 1.25",
      "Base Movement Speed: 3.50",
      "",
      "Skill: Bite",
      "Skill: Roar",
      "",
      "Spawn: The Grelwood (Act 1)",
      "Mud Burrow (Map)",
    ]);
    fireEvent.mouseLeave(availableRow);
    expect(screen.queryByRole("tooltip")).toBeNull();

    const inBuild = dialog.getByRole("list", { name: "Monsters in build" });
    const chosenRow = within(inBuild).getByRole("button", { name: "Bristle Boar" });
    fireEvent.focus(chosenRow);
    expect(screen.getByRole("tooltip").firstElementChild?.textContent).toBe("Bristle Boar");
    fireEvent.blur(chosenRow);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
