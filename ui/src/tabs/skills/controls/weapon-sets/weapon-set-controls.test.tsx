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

const ALL_SETS: SkillWeaponSets = { set1: true, set2: true, set3: true };
const SET1_ONLY: SkillWeaponSets = { set1: true, set2: false, set3: false };
const SET2_ONLY: SkillWeaponSets = { set1: false, set2: true, set3: false };
const SET1_AND_3: SkillWeaponSets = { set1: true, set2: false, set3: true };
const SET2_AND_3: SkillWeaponSets = { set1: false, set2: true, set3: true };

const CHOICE: GroupWeaponSets = {
  count: 2,
  fixed: null,
  sets: ALL_SETS,
  valid: [true, true, true],
};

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
    [ALL_SETS, "Set 1", SET2_AND_3],
    [ALL_SETS, "Set 2", SET1_AND_3],
    [SET1_AND_3, "Set 2", ALL_SETS],
    [SET2_AND_3, "Set 1", ALL_SETS],
  ] as const)("changes %o with a click on %s to %o", (sets, label, next) => {
    const { onChange } = renderControls({ sets });
    fireEvent.click(screen.getByLabelText(`${label} of Arc`));
    expect(onChange).toHaveBeenCalledExactlyOnceWith(next);
  });

  it("renders Set 3 when count is 3 and allows toggling it", () => {
    const threeSets = 3;
    const { boxes, onChange } = renderControls({ count: threeSets, sets: ALL_SETS });
    expect(boxes).toHaveLength(threeSets);
    fireEvent.click(screen.getByLabelText("Set 3 of Arc"));
    expect(onChange).toHaveBeenCalledExactlyOnceWith({ set1: true, set2: true, set3: false });
  });

  it("keeps the only set of the group", () => {
    const { boxes } = renderControls({ sets: SET2_ONLY });
    expect(states(boxes)).toStrictEqual([
      [false, false],
      [true, true],
    ]);
  });

  it("explains a set whose weapons cannot use the skill", () => {
    const { boxes } = renderControls({ sets: SET1_ONLY, valid: [true, false, true] });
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
    const edited = await client.updateSkillGroup({ groupIndex: 0, weaponSets: SET2_ONLY });
    expect(weaponSetsOf(edited)).toStrictEqual({ ...CHOICE, sets: SET2_ONLY });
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
