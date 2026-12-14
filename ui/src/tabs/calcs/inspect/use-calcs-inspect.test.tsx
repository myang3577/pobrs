// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

// BuildView objects and mock callbacks are mutable types that the rule rejects.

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
  evaluatedBuild,
  stubInspection,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { createMockClient } from "../../../backend/mock-backend";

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
  fireEvent.change(screen.getByLabelText("Socket Group"), { target: { value } });
}
function pickerValue(): string {
  return screen.getByLabelText<HTMLSelectElement>("Socket Group").value;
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
    ).resolves.toStrictEqual(["0", 3]);
  });

  it("clears the target when deleting a same-name group whose sibling shifts into its index", async () => {
    const { build, main } = await baseDemoBuild();
    const groupB = skillGroupFrom(main, null, { level: 20, name: "Fireball" });
    const groupC = skillGroupFrom(main, null, { level: 1, name: "Fireball" });
    await expect(
      deleteInspectedGroup(build, [main, groupB, groupC], [main, groupC]),
    ).resolves.toStrictEqual(["0", 3]);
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
    expect(pickerValue()).toBe("0");
    rerender(calcsElement({ build: withTwo, buildRevision: 3 }, inspectCalcs));
    expect([pickerValue(), inspectCalcs.mock.calls.length]).toStrictEqual(["0", 4]);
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
      screen.queryByRole("status"),
      screen.queryByRole("region", { name: "Skill Hit Damage" }),
    ]).toStrictEqual([null, null]);
    pendingB.resolve(stubInspection(withTwo, 8888));
    await vi.waitFor(() => {
      expect(screen.getByRole("region", { name: "Skill Hit Damage" }).textContent).toContain(
        "8,888",
      );
    });
  });

  it("keeps PoE 2 non-main Companion group selected when its minion choice renames the gem", async () => {
    const { build, main } = await baseDemoBuild();
    const poe2Build: BuildView = { ...build, game: "poe2", main_socket_group: 1 };
    const wolf = skillGroupFrom(main, null, { name: "Companion: Wolf" });
    const boar = skillGroupFrom(main, null, { name: "Companion: Boar" });
    const inspectCalcs = vi
      .fn<(target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>>()
      .mockResolvedValue(stubInspection(poe2Build, 4000));

    const { rerender } = render(
      calcsElement(
        { build: { ...poe2Build, skills: [main, wolf] }, buildRevision: 1 },
        inspectCalcs,
      ),
    );
    pickGroup("1");
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({ group_index: 1 });
    });

    rerender(
      calcsElement(
        { build: { ...poe2Build, skills: [main, boar] }, buildRevision: 2 },
        inspectCalcs,
      ),
    );
    expect(pickerValue()).toBe("1");
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({ group_index: 1 });
    });
  });
});

const HOVER_BREAKDOWN = {
  label: "Total",
  parts: [
    {
      breakdown: { lines: [[{ color: null, text: "Base: 100" }]], radius: null, tables: [] },
      label: null,
      mods: [],
    },
  ],
};

function hoverInspectFor(
  build: BuildView,
): ReturnType<
  typeof vi.fn<(target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>>
> {
  return vi
    .fn<(target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>>()
    .mockImplementation(async (_target, cell) => {
      await Promise.resolve();
      const base = stubInspection(build, 4000);
      if (cell !== undefined) {
        return { ...base, cell_breakdown: HOVER_BREAKDOWN };
      }
      return base;
    });
}

describe("calcs hover breakdown fetch", () => {
  it("fetches only cell breakdown on hover and makes zero calls when leaving a cell", async () => {
    const { build } = await baseDemoBuild();
    const inspectCalcs = hoverInspectFor(build);

    render(calcsElement({ build, buildRevision: 1 }, inspectCalcs));
    const cellButton = await screen.findByRole("button", { name: /4,000/u });
    expect(inspectCalcs.mock.calls).toStrictEqual([[{ group_index: 0 }]]);

    fireEvent.mouseEnter(cellButton);
    await vi.waitFor(() => {
      expect(screen.getByText("Base: 100")).toBeInstanceOf(HTMLElement);
    });
    expect(inspectCalcs.mock.calls).toStrictEqual([
      [{ group_index: 0 }],
      [{ group_index: 0 }, "TotalDPS"],
    ]);

    fireEvent.mouseLeave(cellButton);
    await vi.waitFor(() => {
      expect(screen.queryByText("Base: 100")).toBeNull();
    });
    expect(inspectCalcs).toHaveBeenCalledTimes(2);
  });
});

async function loadedMockClient(): Promise<ReturnType<typeof createMockClient>> {
  const client = createMockClient();
  await client.loadGameData("poe1", "/data");
  await client.importBuild(POE1_XML, "new");
  return client;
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
});
