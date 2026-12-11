// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Null values mirror Rust.
/* oxlint-disable unicorn/no-null */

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
} from "../../../testing/test-support";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { GetStatBreakdown } from "../use-stat-breakdown";
import type { SkillChoices } from "../../../backend/types/skill-choices";
import { createMockClient } from "../../../backend/mock-backend";

type Inspect = (target: CalcsSkillTarget) => Promise<CalcsInspectView>;

/** The demo build with a second group that has a Vaal gem with three skill parts. */
async function twoGroupBuild(): Promise<BuildView> {
  const build = await evaluatedBuild(POE1_XML);
  const [main] = build.skills;
  if (main === undefined) {
    throw new Error("the demo build has no skill group");
  }
  const [gem] = main.gems;
  if (gem === undefined) {
    throw new Error("the demo group has no gem");
  }
  const second: SkillGroupView = {
    ...main,
    active_skill_gems: [0, 0],
    active_skill_part_counts: [3, 3],
    active_skills: ["Vaal Fireball", "Fireball"],
    gems: [{ ...gem, name_spec: "Vaal Fireball", part_count: 3 }],
    label: "Spells",
  };
  return { ...build, skills: [main, second] };
}

function inspection(build: BuildView, totalDps: number): CalcsInspectView {
  return {
    flags: build.flags,
    full_dps_skills: [],
    non_finite_stats: {},
    skill_choices: null,
    stats: { ...build.stats, TotalDPS: totalDps },
    strings: build.strings,
    warnings: [],
  };
}

function totalDpsText(): string | null | undefined {
  const card = within(screen.getByRole("region", { name: "Skill Offence card" }));
  return card.getByText("Total DPS").closest(".stat-row")?.textContent;
}

async function noBreakdown(): Promise<StatBreakdown | undefined> {
  await Promise.resolve();
  return undefined;
}

function renderCalcs(
  build: BuildView,
  inspectCalcs: Inspect,
  getStatBreakdown: GetStatBreakdown = noBreakdown,
): void {
  render(
    <CalcsTabHarness
      build={build}
      buildRevision={1}
      getStatBreakdown={getStatBreakdown}
      inspectCalcs={inspectCalcs}
    />,
  );
}

function selectGroup(value: string): void {
  fireEvent.change(screen.getByLabelText("Calcs skill group"), { target: { value } });
}

describe("calcs skill bar", () => {
  it("shows the main skill without a backend call and lists every group", async () => {
    const build = await twoGroupBuild();
    const inspectCalcs = vi.fn<Inspect>();
    renderCalcs(build, inspectCalcs);

    const select = screen.getByLabelText<HTMLSelectElement>("Calcs skill group");
    expect([...select.options].map((option) => option.textContent)).toStrictEqual([
      "Main Skill",
      "1: Main",
      "2: Spells",
    ]);
    expect(select.value).toBe("main");
    expect(screen.queryByLabelText("Calcs active skill")).toBeNull();
    expect(inspectCalcs).not.toHaveBeenCalled();
    expect(totalDpsText()).toContain("125,430.5");
  });

  it("calculates another group without changing the build and uses it for breakdowns", async () => {
    const build = await twoGroupBuild();
    const before = structuredClone(build);
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(inspection(build, 2000));
    const getStatBreakdown = vi.fn<GetStatBreakdown>(noBreakdown);
    renderCalcs(build, inspectCalcs, getStatBreakdown);

    selectGroup("1");
    await vi.waitFor(() => {
      expect(totalDpsText()).toContain("2,000.0");
    });
    expect(inspectCalcs).toHaveBeenCalledExactlyOnceWith({ group_index: 1 });
    expect(build).toStrictEqual(before);

    const card = within(screen.getByRole("region", { name: "Skill Offence card" }));
    fireEvent.click(card.getByRole("button", { name: "Total DPS" }));
    await vi.waitFor(() => {
      expect(getStatBreakdown).toHaveBeenCalledWith("TotalDPS", { group_index: 1 });
    });

    selectGroup("main");
    expect(totalDpsText()).toContain("125,430.5");
    expect(inspectCalcs).toHaveBeenCalledExactlyOnceWith({ group_index: 1 });
  });

  it("selects the active skill and the choices of the inspected group", async () => {
    const build = await twoGroupBuild();
    const choices: SkillChoices = {
      mines: null,
      minion: null,
      part: 1,
      parts: ["Arrow", "Explosion", "Burning Ground"],
      stages: null,
      stat_set: 1,
      stat_sets: [],
    };
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValue({ ...inspection(build, 500), skill_choices: choices });
    renderCalcs(build, inspectCalcs);

    selectGroup("1");
    const active = screen.getByLabelText<HTMLSelectElement>("Calcs active skill");
    expect([...active.options].map((option) => option.textContent)).toStrictEqual([
      "Vaal Fireball",
      "Fireball",
    ]);
    fireEvent.change(active, { target: { value: "2" } });
    const part = await screen.findByLabelText<HTMLSelectElement>("Calcs skill part");
    expect([...part.options].map((option) => option.textContent)).toStrictEqual(choices.parts);
    fireEvent.change(part, { target: { value: "3" } });

    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({
        active_skill: 2,
        group_index: 1,
        skill_part: 3,
      });
    });
    expect(inspectCalcs.mock.calls.map(([target]) => target)).toStrictEqual([
      { group_index: 1 },
      { active_skill: 2, group_index: 1 },
      { active_skill: 2, group_index: 1, skill_part: 3 },
    ]);
  });

  it("ignores a response of an earlier selection that resolves after a newer one", async () => {
    const build = await twoGroupBuild();
    const first = createDeferred<CalcsInspectView>();
    const second = createDeferred<CalcsInspectView>();
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockImplementationOnce(async () => first.promise)
      .mockImplementationOnce(async () => second.promise);
    renderCalcs(build, inspectCalcs);

    selectGroup("1");
    expect(screen.getByRole("status").textContent).toBe("Calculating…");
    selectGroup("0");
    second.resolve(inspection(build, 700));
    await vi.waitFor(() => {
      expect(totalDpsText()).toContain("700.0");
    });

    first.resolve(inspection(build, 9999));
    await act(async () => {
      await first.promise;
    });
    expect(totalDpsText()).toContain("700.0");
    expect(screen.queryByText("Calculating…")).toBeNull();
  });

  it("shows a failed calculation and keeps the main skill available", async () => {
    const build = await twoGroupBuild();
    const inspectCalcs = vi.fn<Inspect>().mockRejectedValue("skill part 4 is not in 1..=3");
    renderCalcs(build, inspectCalcs);

    selectGroup("1");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("skill part 4 is not in 1..=3");
    selectGroup("main");
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("mock Calcs inspection", () => {
  it("calculates another skill without making the build dirty or changing the main skill", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    await client.importBuild(POE1_XML);
    const before = await currentBuild(client);

    const view = await client.inspectCalcs({ active_skill: 1, group_index: 0, skill_part: 1 });
    expect(view.stats["TotalDPS"]).toBe(before.stats["TotalDPS"]);
    await expect(client.inspectCalcs({ group_index: 3 })).rejects.toThrow("skill group 3");
    await expect(client.inspectCalcs({ active_skill: 2, group_index: 0 })).rejects.toThrow(
      "active skill 2",
    );

    const after = await currentBuild(client);
    expect([after.is_dirty, after.main_socket_group, after.stats]).toStrictEqual([
      false,
      before.main_socket_group,
      before.stats,
    ]);
  });
});
