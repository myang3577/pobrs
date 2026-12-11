// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

// BuildView objects and mock callbacks are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  CalcsInspectView,
  CalcsSkillTarget,
  SkillGroupView,
  StatBreakdown,
} from "../../../backend/types";
import {
  CalcsTabHarness,
  POE1_XML,
  createDeferred,
  currentBuild,
  evaluatedBuild,
  stubInspection,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { createMockClient } from "../../../backend/mock-backend";
import { mockInspectCalcs } from "../../../backend/mock-build/skills";

type Inspect = (target: CalcsSkillTarget) => Promise<CalcsInspectView>;

async function emptyBreakdown(): Promise<StatBreakdown | undefined> {
  await Promise.resolve();
  return undefined;
}

async function baseDemoBuild(): Promise<{
  readonly build: BuildView;
  readonly main: SkillGroupView;
}> {
  const build = await evaluatedBuild(POE1_XML);
  const [main] = build.skills;
  if (main === undefined) {
    throw new Error("missing demo group");
  }
  return { build, main };
}

function skillGroupFrom(
  base: SkillGroupView,
  label: string | null,
  spec: { readonly level?: number; readonly name: string },
): SkillGroupView {
  const [gem] = base.gems;
  if (gem === undefined) {
    throw new Error("missing demo gem");
  }
  return {
    ...base,
    active_skill_gems: [0],
    active_skill_part_counts: [gem.part_count],
    active_skills: [spec.name],
    gems: [{ ...gem, level: spec.level ?? 20, name_spec: spec.name }],
    label,
  };
}

function calcsElement(
  next: { readonly build: BuildView; readonly buildRevision: number },
  inspectCalcs: Inspect,
): ReturnType<typeof CalcsTabHarness> {
  return (
    <CalcsTabHarness
      build={next.build}
      buildRevision={next.buildRevision}
      getStatBreakdown={emptyBreakdown}
      inspectCalcs={inspectCalcs}
    />
  );
}

function pickGroup(value: string): void {
  fireEvent.change(screen.getByLabelText("Calcs skill group"), { target: { value } });
}
function pickerValue(): string {
  return screen.getByLabelText<HTMLSelectElement>("Calcs skill group").value;
}

async function deleteInspectedGroup(
  build: BuildView,
  before: readonly SkillGroupView[],
  after: readonly SkillGroupView[],
): Promise<readonly [string, number]> {
  const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(stubInspection(build, 4000));
  const { rerender } = render(
    calcsElement({ build: { ...build, skills: before }, buildRevision: 1 }, inspectCalcs),
  );
  pickGroup("1");
  await vi.waitFor(() => {
    expect(inspectCalcs).toHaveBeenLastCalledWith({ group_index: 1 });
  });
  rerender(calcsElement({ build: { ...build, skills: after }, buildRevision: 2 }, inspectCalcs));
  return [pickerValue(), inspectCalcs.mock.calls.length];
}

describe("calcs inspection invalidation and pending state", () => {
  it("clears the target instead of retargeting C when inspected group B is deleted", async () => {
    const { build, main } = await baseDemoBuild();
    const groupB = skillGroupFrom(main, "Group B", { name: "Fireball" });
    const groupC = skillGroupFrom(main, "Group C", { name: "Arc" });
    await expect(
      deleteInspectedGroup(build, [main, groupB, groupC], [main, groupC]),
    ).resolves.toStrictEqual(["main", 3]);
  });

  it("clears the target when deleting a same-name group whose sibling shifts into its index", async () => {
    const { build, main } = await baseDemoBuild();
    const groupB = skillGroupFrom(main, null, { level: 20, name: "Fireball" });
    const groupC = skillGroupFrom(main, null, { level: 1, name: "Fireball" });
    await expect(
      deleteInspectedGroup(build, [main, groupB, groupC], [main, groupC]),
    ).resolves.toStrictEqual(["main", 3]);
  });

  it("genuinely clears stored state when the last group is deleted so undo cannot reactivate it", async () => {
    const { build, main } = await baseDemoBuild();
    const withTwo: BuildView = {
      ...build,
      skills: [main, skillGroupFrom(main, "Group B", { name: "Fireball" })],
    };
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(stubInspection(build, 4000));
    const { rerender } = render(calcsElement({ build: withTwo, buildRevision: 1 }, inspectCalcs));
    pickGroup("1");
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({ group_index: 1 });
    });
    rerender(calcsElement({ build: { ...build, skills: [main] }, buildRevision: 2 }, inspectCalcs));
    expect(pickerValue()).toBe("main");
    rerender(calcsElement({ build: withTwo, buildRevision: 3 }, inspectCalcs));
    expect([pickerValue(), inspectCalcs.mock.calls.length]).toStrictEqual(["main", 4]);
  });

  it("does not display target A's sections while target B is pending", async () => {
    const { build, main } = await baseDemoBuild();
    const withTwo: BuildView = {
      ...build,
      skills: [main, skillGroupFrom(main, "Group B", { name: "Fireball" })],
    };
    const pendingB = createDeferred<CalcsInspectView>();
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValueOnce(stubInspection(withTwo, 1111))
      .mockResolvedValueOnce(stubInspection(withTwo, 2222))
      .mockImplementationOnce(async () => pendingB.promise);

    render(calcsElement({ build: withTwo, buildRevision: 1 }, inspectCalcs));
    pickGroup("0");
    await vi.waitFor(() => {
      expect(screen.getByRole("region", { name: "Skill Hit Damage" }).textContent).toContain(
        "2,222",
      );
    });
    pickGroup("1");
    expect([
      screen.getByRole("status").textContent,
      screen.queryByRole("region", { name: "Skill Hit Damage" }),
    ]).toStrictEqual(["Calculating…", null]);
    pendingB.resolve(stubInspection(withTwo, 8888));
    await vi.waitFor(() => {
      expect(screen.getByRole("region", { name: "Skill Hit Damage" }).textContent).toContain(
        "8,888",
      );
    });
  });
});

describe("calcs dual-skill part counts and clamped active index", () => {
  it("reads per-skill part counts so Frozen Sweep exposes its 2 parts while Frozen Legion hides them", async () => {
    const { build, main } = await baseDemoBuild();
    const dualGroup: SkillGroupView = {
      ...skillGroupFrom(main, "Legion", { name: "Frozen Legion" }),
      active_skill_gems: [0, 0],
      active_skill_part_counts: [0, 2],
      active_skills: ["Frozen Legion", "Frozen Sweep"],
      main_active_skill: 1,
    };
    const dualBuild: BuildView = { ...build, skills: [main, dualGroup] };
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(stubInspection(dualBuild, 5000));
    render(calcsElement({ build: dualBuild, buildRevision: 1 }, inspectCalcs));
    pickGroup("1");
    expect(screen.queryByLabelText("Calcs skill part")).toBeNull();
    fireEvent.change(screen.getByLabelText("Calcs active skill"), { target: { value: "2" } });
    const partSelect = screen.getByLabelText<HTMLSelectElement>("Calcs skill part");
    expect([...partSelect.options].map((option) => option.value)).toStrictEqual(["1", "2"]);
    fireEvent.change(partSelect, { target: { value: "2" } });
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({
        active_skill: 2,
        group_index: 1,
        skill_part: 2,
      });
    });
  });

  it("clamps a stale stored main_active_skill so the part selector stays visible", async () => {
    const { build, main } = await baseDemoBuild();
    const staleGroup: SkillGroupView = {
      ...skillGroupFrom(main, "Stale", { name: "Frozen Sweep" }),
      active_skill_part_counts: [2],
      main_active_skill: 3,
    };
    const staleBuild: BuildView = { ...build, skills: [main, staleGroup] };
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(stubInspection(staleBuild, 5000));
    render(calcsElement({ build: staleBuild, buildRevision: 1 }, inspectCalcs));
    pickGroup("1");
    const partSelect = screen.getByLabelText<HTMLSelectElement>("Calcs skill part");
    expect([...partSelect.options].map((option) => option.value)).toStrictEqual(["1", "2"]);
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenCalledWith({ group_index: 1 });
    });
  });
});

async function loadedMockClient(): Promise<ReturnType<typeof createMockClient>> {
  const client = createMockClient();
  await client.loadGameData("poe1", "/data");
  await client.importBuild(POE1_XML);
  return client;
}

function buildWithSavedPart(current: BuildView): BuildView {
  const [mainGroup] = current.skills;
  const [mainGem] = mainGroup?.gems ?? [];
  if (mainGroup === undefined || mainGem === undefined) {
    throw new Error("missing demo main gem");
  }
  const updated: SkillGroupView = {
    ...mainGroup,
    active_skill_part_counts: [3],
    gems: [{ ...mainGem, part_count: 3, skill_part: 2 }, ...mainGroup.gems.slice(1)],
  };
  return { ...current, skills: [updated, ...current.skills.slice(1)] };
}

describe("mock Calcs inspection and Full DPS parity", () => {
  it("aligns FullDPS total, rows, breakdown components, and MainSkillName with the resolved target", async () => {
    const client = await loadedMockClient();
    await client.addSkillGroup("Spells", "Helmet");
    const withoutFullDps = await client.addGem({
      gemId: "Gems/Fireball",
      groupIndex: 1,
      level: 20,
      nameSpec: "Fireball",
      quality: 0,
      skillId: "Fireball",
    });
    const inspectedNone = await client.inspectCalcs({ group_index: 1 });
    expect([
      withoutFullDps.skills[0]?.active_skill_part_counts,
      withoutFullDps.skills[1]?.active_skill_part_counts,
      withoutFullDps.stats["FullDPS"],
      inspectedNone.stats["FullDPS"],
    ]).toStrictEqual([[0], [0], 0, 0]);
    const build = await client.setSkillGroupFullDps(1, true);
    const breakdown = await client.getStatBreakdown("FullDPS");
    const inspected = await client.inspectCalcs({ group_index: 1 });
    const rowSum = inspected.full_dps_skills.reduce((sum, row) => sum + row.combined_dps, 0);
    expect([
      build.full_dps_skills.length,
      build.full_dps_skills[0]?.combined_dps,
      build.full_dps_skills[0]?.share_percent,
      build.stats["FullDPS"],
      breakdown?.final_value,
      breakdown?.components?.[0]?.value,
      inspected.strings["MainSkillName"],
      inspected.stats["FullDPS"],
    ]).toStrictEqual([1, 25_000, 100, 25_000, 25_000, 25_000, "Fireball", rowSum]);
    expect(inspected.full_dps_skills[0]?.combined_dps).toBeGreaterThan(25_000);
  });

  it("accepts default {} on empty skills, rejects explicit part on empty group, and keeps saved part", async () => {
    const client = await loadedMockClient();
    await client.addSkillGroup("Empty", null);
    await expect(client.inspectCalcs({ group_index: 1, skill_part: 1 })).rejects.toThrow(
      "the skill group has no active skill",
    );
    const withSavedPart = buildWithSavedPart(await currentBuild(client));
    const loaded = new Set<"poe1" | "poe2">(["poe1"]);
    const omittedPart = mockInspectCalcs(withSavedPart, loaded, { group_index: 0 });
    const explicitPart1 = mockInspectCalcs(withSavedPart, loaded, {
      group_index: 0,
      skill_part: 1,
    });
    expect(omittedPart.stats["TotalDPS"]).toBe(withSavedPart.stats["TotalDPS"]);
    expect(explicitPart1.stats["TotalDPS"]).not.toBe(withSavedPart.stats["TotalDPS"]);
    await client.removeSkillGroup(1);
    await client.removeSkillGroup(0);
    const emptyBuild = await currentBuild(client);
    const defaultView = await client.inspectCalcs({});
    expect([emptyBuild.skills.length, defaultView.stats]).toStrictEqual([0, emptyBuild.stats]);
  });
});
