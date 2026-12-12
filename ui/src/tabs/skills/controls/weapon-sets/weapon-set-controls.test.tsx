// Mock backend and IPC payloads use null for Rust Option::None.
/* oxlint-disable unicorn/no-null */

// A test renders its inline props one time.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type { BuildView, IpcClient } from "../../../../backend/types";
import type { GroupWeaponSets, SkillWeaponSets } from "../../../../backend/types/gems";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { WeaponSetControls } from "./WeaponSetControls";
import { createMockClient } from "../../../../backend/mock-backend";
import { parseBuildView } from "../../../../backend/validate/build-view";

const CHOICE: GroupWeaponSets = { fixed: null, set1_valid: true, set2_valid: true, sets: "both" };

interface Rendered {
  readonly boxes: readonly HTMLInputElement[];
  readonly onChange: (sets: SkillWeaponSets) => void;
}

function renderControls(patch: Partial<GroupWeaponSets>): Rendered {
  const onChange = vi.fn<(sets: SkillWeaponSets) => void>();
  render(
    <WeaponSetControls weaponSets={{ ...CHOICE, ...patch }} groupTitle="Arc" onChange={onChange} />,
  );
  return { boxes: screen.getAllByRole<HTMLInputElement>("checkbox"), onChange };
}

function states(boxes: readonly HTMLInputElement[]): readonly (readonly [boolean, boolean])[] {
  return boxes.map((box) => [box.checked, box.disabled] as const);
}

describe(WeaponSetControls, () => {
  it.each([
    ["both", "Set 1", "set2"],
    ["both", "Set 2", "set1"],
    ["set1", "Set 2", "both"],
    ["set2", "Set 1", "both"],
  ] as const)("changes %s with a click on %s to %s", (sets, label, next) => {
    const { onChange } = renderControls({ sets });
    fireEvent.click(screen.getByLabelText(`${label} of Arc`));
    expect(onChange).toHaveBeenCalledExactlyOnceWith(next);
  });

  it("keeps the only set of the group", () => {
    const { boxes } = renderControls({ sets: "set2" });
    expect(states(boxes)).toStrictEqual([
      [false, false],
      [true, true],
    ]);
  });

  it("explains a set whose weapons cannot use the skill", () => {
    const { boxes } = renderControls({ set2_valid: false, sets: "set1" });
    expect(states(boxes)).toStrictEqual([
      [true, true],
      [false, true],
    ]);
    const label = screen.getByTitle(
      "This skill cannot be used with the weapons equipped in Set 2.",
    );
    expect(label.className).toContain("weapon-set-invalid");
  });

  it.each([
    ["item", "Skills granted by items"],
    ["default_attack", "Default attack skills"],
    ["reserves_in_all_sets", "This skill reserves Spirit"],
  ] as const)("does not change the sets of a skill with the fixed sets %s", (fixed, text) => {
    const { boxes } = renderControls({ fixed });
    expect(boxes.map((box) => box.disabled)).toStrictEqual([true, true]);
    expect(screen.getAllByTitle(text, { exact: false })).toHaveLength(boxes.length);
  });
});

function weaponSetsOf(view: BuildView): GroupWeaponSets | null | undefined {
  const [group] = view.skills;
  return group?.weapon_sets;
}

async function demoClient(): Promise<IpcClient> {
  const client = createMockClient();
  await client.importBuild("<PathOfBuilding2><Build level='1'/></PathOfBuilding2>", "new");
  return client;
}

/** The weapon sets of the first group of `view` when the backend sends `sets`. */
function parseWith(view: BuildView | undefined, sets: unknown): unknown {
  const skills = view?.skills.map((group) => ({ ...group, weapon_sets: sets }));
  return weaponSetsOf(parseBuildView({ ...view, skills }, "get_build_view"));
}

describe("skill group weapon sets", () => {
  it("edits the weapon sets of a PoE 2 group in the mock backend", async () => {
    const client = await demoClient();
    const edited = await client.updateSkillGroup({ groupIndex: 0, weaponSets: "set2" });
    expect(weaponSetsOf(edited)).toStrictEqual({ ...CHOICE, sets: "set2" });
    expect(weaponSetsOf(await client.undoBuild())).toStrictEqual(CHOICE);
  });

  it("validates the weapon sets of a group", async () => {
    const client = await demoClient();
    const view = await client.getBuildView();
    expect(parseWith(view, CHOICE)).toStrictEqual(CHOICE);
    expect(parseWith(view, null)).toBeNull();
    expect(() => parseWith(view, { ...CHOICE, sets: "neither" })).toThrow("weapon_sets.sets");
    expect(() => parseWith(view, { ...CHOICE, fixed: "other" })).toThrow("weapon_sets.fixed");
  });
});
