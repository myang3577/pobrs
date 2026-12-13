// Test bodies read as one sequence of user steps.

// Indexes, counts, and bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock backend and IPC payloads use null for Rust Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, GemView, SkillGroupView } from "../../../backend/types";
import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient } from "../../../backend/ipc";
import { createMockClient } from "../../../backend/mock-backend";
import { demoBuild } from "../../../backend/mock-demo";
import { parseBuildView } from "../../../backend/validate/build-view";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

function demoSkillFixture(): {
  readonly base: BuildView;
  readonly baseGroup: SkillGroupView;
  readonly baseGem: GemView;
} {
  const base = demoBuild("poe1", false);
  const [baseGroup] = base.skills;
  const baseGem = baseGroup?.gems[0];
  if (baseGroup === undefined || baseGem === undefined) {
    throw new Error("missing demo skill fixture");
  }
  return { base, baseGem, baseGroup };
}

describe("skill and gem calc IPC validators and mock backend", () => {
  it("validates gem mine/stage counts and group count/main active skill", () => {
    const { base, baseGem, baseGroup } = demoSkillFixture();
    const parsed = parseBuildView(
      {
        ...base,
        skills: [
          {
            ...baseGroup,
            active_skill_gems: [0, 0],
            active_skill_part_counts: [0, 0],
            active_skills: ["Vaal Fireball", "Fireball"],
            gems: [
              {
                ...baseGem,
                count: 4,
                is_support: false,
                skill_mine_count: 6,
                skill_stage_count: 5,
              },
            ],
            group_count: 2,
            main_active_skill: 2,
          },
        ],
      },
      "get_build_view",
    );
    const [group] = parsed.skills;
    expect([
      group?.active_skills,
      group?.group_count,
      group?.main_active_skill,
      group?.gems[0]?.count,
      group?.gems[0]?.is_support,
      group?.gems[0]?.skill_mine_count,
      group?.gems[0]?.skill_stage_count,
    ]).toStrictEqual([["Vaal Fireball", "Fireball"], 2, 2, 4, false, 6, 5]);

    const badActiveSkills = { ...base, skills: [{ ...baseGroup, active_skills: [1] }] };
    expect(() => parseBuildView(badActiveSkills, "get_build_view")).toThrow("active_skills");
    const badGroup = { ...base, skills: [{ ...baseGroup, main_active_skill: "2" }] };
    expect(() => parseBuildView(badGroup, "get_build_view")).toThrow("main_active_skill");
    const badMine = {
      ...base,
      skills: [{ ...baseGroup, gems: [{ ...baseGem, skill_mine_count: "5" }] }],
    };
    expect(() => parseBuildView(badMine, "get_build_view")).toThrow("skill_mine_count");
  });

  it("forwards gem, Calcs choice, and skill group edits over Tauri IPC", async () => {
    const valid = demoBuild("poe1", false);
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<BuildView>>()
      .mockResolvedValue(valid);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.updateGem({
      count: 3,
      gemIndex: 0,
      groupIndex: 0,
      skillMineCount: null,
      skillStageCount: 5,
    });
    await client.updateCalcsSkillChoices({
      activeSkill: 2,
      choices: { stages: null },
      groupIndex: 1,
    });
    await client.updateSkillGroup({
      groupCount: 4,
      groupIndex: 0,
      label: "Boss",
      mainActiveSkill: 2,
      slot: null,
      weaponSets: { set1: false, set2: true, set3: false },
    });

    expect(invoke.mock.calls).toStrictEqual([
      [
        "update_gem",
        {
          gemIndex: 0,
          groupIndex: 0,
          patch: { count: 3, skillMineCount: null, skillStageCount: 5 },
        },
      ],
      ["update_calcs_skill_choices", { activeSkill: 2, choices: { stages: null }, groupIndex: 1 }],
      [
        "update_skill_group",
        {
          groupIndex: 0,
          patch: {
            groupCount: 4,
            label: "Boss",
            mainActiveSkill: 2,
            slot: null,
            weaponSets: { set1: false, set2: true, set3: false },
          },
        },
      ],
    ]);
  });

  it("round-trips gem and group calc edits with undo/redo in the mock backend", async () => {
    const client = createMockClient();
    await client.importBuild("<PathOfBuilding><Build level='1'/></PathOfBuilding>", "new");

    const gemEdited = await client.updateGem({
      count: 4,
      gemIndex: 0,
      groupIndex: 0,
      skillMineCount: 6,
      skillStageCount: 3,
    });
    expect(gemEdited.skills[0]?.gems[0]).toMatchObject({
      count: 4,
      skill_mine_count: 6,
      skill_stage_count: 3,
    });

    const groupEdited = await client.updateSkillGroup({
      groupCount: 5,
      groupIndex: 0,
      label: "Clear",
      mainActiveSkill: 2,
      slot: "Weapon 2 Swap",
    });
    expect(groupEdited.skills[0]).toMatchObject({
      group_count: 5,
      label: "Clear",
      main_active_skill: 2,
      slot: "Weapon 2 Swap",
    });

    const undone = await client.undoBuild();
    expect(undone.skills[0]).toMatchObject({
      group_count: null,
      label: "Main",
      main_active_skill: 1,
      slot: "Weapon 1",
    });

    const redone = await client.redoBuild();
    expect(redone.skills[0]?.group_count).toBe(5);
  });
});
