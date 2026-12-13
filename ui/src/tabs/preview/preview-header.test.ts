import type { BuildView, GemView, SkillGroupView } from "../../backend/types";
import { describe, expect, it } from "vitest";
import { buildPreviewHeader } from "./preview-header";
import { demoBuild } from "../../backend/mock-demo";

function mainGroupFixture(build: BuildView): SkillGroupView {
  const [group] = build.skills;
  if (group === undefined) {
    throw new Error("expected the demo main skill group");
  }
  return group;
}

function inactiveGroupFixtures(): readonly (readonly [string, readonly GemView[]])[] {
  const { gems } = mainGroupFixture(demoBuild("poe1", true));
  const active = gems.find((gem) => !gem.is_support);
  const support = gems.find((gem) => gem.is_support);
  if (active === undefined || support === undefined) {
    throw new Error("expected a demo active gem and support gem");
  }
  return [
    ["support only", [support]],
    ["disabled active skill", [{ ...active, enabled: false }, support]],
  ];
}

describe(buildPreviewHeader, () => {
  it("formats level, ascendancy, main active skill, game, and tree version", () => {
    const header = buildPreviewHeader(demoBuild("poe1", true));
    expect(header).toMatchObject({
      ascendClassName: "Juggernaut",
      className: "Marauder",
      gameLabel: "PoE 1",
      mainSkill: "Cleave",
      title: "Level 90 Juggernaut Cleave",
      treeVersion: "3.30",
    });
  });

  it("omits a stale calculated name when there are no groups", () => {
    const build = {
      ...demoBuild("poe2", false),
      ascend_class_name: "",
      class_name: "Sorceress",
      level: 42,
      skills: [],
      strings: { MainSkillName: "Spark" },
      tree_version: "",
    };
    expect(buildPreviewHeader(build, "1_0")).toMatchObject({
      gameLabel: "PoE 2",
      title: "Level 42 Sorceress",
      treeVersion: "1.0",
    });
  });

  it("uses the base class when an unascended import has the None sentinel", () => {
    const imported = {
      ...demoBuild("poe1", false),
      ascend_class_name: "None",
      class_name: "Scion",
      level: 1,
      skills: [],
    };
    expect(buildPreviewHeader(imported).title).toBe("Level 1 Scion");
  });

  it("clamps the main group and active skill to the backend choices", () => {
    const build = demoBuild("poe1", true);
    const last = {
      ...mainGroupFixture(build),
      active_skills: ["Vaal Arc", "Arc"],
      main_active_skill: 9,
    };
    const header = buildPreviewHeader({
      ...build,
      main_socket_group: 9,
      skills: [...build.skills, last],
    });
    expect(header.mainSkill).toBe("Arc");
    expect(
      buildPreviewHeader({ ...build, skills: [{ ...last, main_active_skill: 0 }] }).mainSkill,
    ).toBe("Vaal Arc");
  });

  it.each(inactiveGroupFixtures())("omits the main skill for a group with %s", (_kind, gems) => {
    const build = demoBuild("poe1", true);
    const group = mainGroupFixture(build);
    const header = buildPreviewHeader({
      ...build,
      skills: [
        {
          ...group,
          active_skill_gems: [],
          active_skill_part_counts: [],
          active_skills: [],
          gems,
        },
      ],
      strings: { MainSkillName: "Cleave" },
    });
    expect(header.title).toBe("Level 90 Juggernaut");
  });
});
