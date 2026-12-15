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
  stubInspection,
} from "../../../testing/test-support";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import type { GetStatBreakdown } from "../use-stat-breakdown";
import { IntegerStepInput } from "./IntegerStepInput";
import type { JSX } from "react";
import type { SkillChoices } from "../../../backend/types/skill-choices";
import { createMockClient } from "../../../backend/mock-backend";

type Inspect = (target: CalcsSkillTarget) => Promise<CalcsInspectView>;
type UpdateChoices = (input: CalcsSkillChoicesInput) => Promise<boolean>;

const NO_CHOICES: SkillChoices = {
  mines: null,
  minion: null,
  part: 1,
  parts: [],
  stages: null,
  stat_set: 1,
  stat_sets: [],
};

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
    display_label: "Spells",
    gems: [{ ...gem, name_spec: "Vaal Fireball", part_count: 3 }],
    label: "Spells",
  };
  return { ...build, skills: [main, second] };
}

/** The build with the active skill `activeSkill` in the Calcs tab. */
function withCalcsSkill(build: BuildView, activeSkill: number): BuildView {
  const skills = build.skills.map((group) => ({ ...group, main_active_skill_calcs: activeSkill }));
  return { ...build, skills };
}

function totalDpsText(): string | null | undefined {
  const section = within(screen.getByRole("region", { name: "Skill Hit Damage" }));
  return section.queryByRole("row", { name: /^Skill DPS:/u })?.textContent;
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
  fireEvent.change(screen.getByLabelText("Socket Group"), { target: { value } });
}

describe("calcs view skill details selector", () => {
  it("starts at concrete group 1 with upstream labels and visible disabled Active Skill", async () => {
    const build = await twoGroupBuild();
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(stubInspection(build, 125_430.5));
    renderCalcs(build, inspectCalcs);

    const select = screen.getByLabelText<HTMLSelectElement>("Socket Group");
    expect([...select.options].map((option) => option.textContent)).toStrictEqual([
      "Main",
      "Spells",
    ]);
    expect(select.value).toBe("0");
    const active = screen.getByLabelText<HTMLSelectElement>("Active Skill");
    expect(active.disabled).toBe(true);
    await vi.waitFor(() => {
      expect(totalDpsText()).toContain("125,430.5");
    });
    expect(inspectCalcs).toHaveBeenCalledExactlyOnceWith({ group_index: 0 });
  });

  it("calculates another group without changing the build", async () => {
    const build = await twoGroupBuild();
    const before = structuredClone(build);
    const inspectCalcs = vi.fn<Inspect>().mockResolvedValue(stubInspection(build, 2000));
    renderCalcs(build, inspectCalcs);

    selectGroup("1");
    await vi.waitFor(() => {
      expect(totalDpsText()).toContain("2,000");
    });
    expect(inspectCalcs).toHaveBeenLastCalledWith({ group_index: 1 });
    expect(build).toStrictEqual(before);

    selectGroup("0");
    await vi.waitFor(() => {
      expect(inspectCalcs).toHaveBeenLastCalledWith({ group_index: 0 });
    });
  });

  it("saves the active skill and its choices and shows the choices of that skill", async () => {
    const build = await twoGroupBuild();
    const withParts = { ...NO_CHOICES, parts: ["Arrow", "Explosion", "Burning Ground"] };
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValueOnce(stubInspection(build, 500))
      .mockResolvedValueOnce({ ...stubInspection(build, 500), skill_choices: NO_CHOICES })
      .mockResolvedValueOnce({ ...stubInspection(build, 500), skill_choices: withParts })
      .mockResolvedValueOnce({ ...stubInspection(build, 500), skill_choices: NO_CHOICES });
    const onUpdateChoices = vi.fn<UpdateChoices>().mockResolvedValue(true);
    function calcsTab(edited: BuildView, buildRevision: number): JSX.Element {
      return (
        <CalcsTabHarness
          build={edited}
          buildRevision={buildRevision}
          getStatBreakdown={noBreakdown}
          inspectCalcs={inspectCalcs}
          onUpdateChoices={onUpdateChoices}
        />
      );
    }
    const { rerender } = render(calcsTab(withCalcsSkill(build, 1), 1));

    selectGroup("1");
    const active = await screen.findByLabelText<HTMLSelectElement>("Active Skill");
    expect([...active.options].map((option) => option.textContent)).toStrictEqual([
      "Vaal Fireball",
      "Fireball",
    ]);
    expect([active.disabled, screen.queryByLabelText("Skill Part")]).toStrictEqual([false, null]);

    fireEvent.change(active, { target: { value: "2" } });
    rerender(calcsTab(withCalcsSkill(build, 2), 2));
    const part = await screen.findByLabelText<HTMLSelectElement>("Skill Part");
    expect([active.value, part.options.length]).toStrictEqual(["2", 3]);
    fireEvent.change(part, { target: { value: "3" } });

    fireEvent.change(active, { target: { value: "1" } });
    rerender(calcsTab(withCalcsSkill(build, 1), 3));
    await vi.waitFor(() => {
      expect(screen.queryByLabelText("Skill Part")).toBeNull();
    });
    expect({
      activeValue: active.value,
      updates: onUpdateChoices.mock.calls.map(([input]) => input),
    }).toStrictEqual({
      activeValue: "1",
      updates: [
        { activeSkill: 2, choices: {}, groupIndex: 1 },
        { choices: { skill_part: 3 }, groupIndex: 1 },
        { activeSkill: 1, choices: {}, groupIndex: 1 },
      ],
    });
  });

  it("ignores a response of an earlier selection that resolves after a newer one", async () => {
    const build = await twoGroupBuild();
    const first = createDeferred<CalcsInspectView>();
    const second = createDeferred<CalcsInspectView>();
    const inspectCalcs = vi
      .fn<Inspect>()
      .mockResolvedValueOnce(stubInspection(build, 1))
      .mockImplementationOnce(async () => first.promise)
      .mockImplementationOnce(async () => second.promise);
    renderCalcs(build, inspectCalcs);

    selectGroup("1");
    expect(screen.queryByText("Calculating…")).toBeNull();
    selectGroup("0");
    second.resolve(stubInspection(build, 700));
    await vi.waitFor(() => {
      expect(totalDpsText()).toContain("700");
    });

    first.resolve(stubInspection(build, 9999));
    await act(async () => {
      await first.promise;
    });
    expect(totalDpsText()).toContain("700");
  });
});

describe("mock Calcs inspection", () => {
  it("calculates another skill without making the build dirty or changing the main skill", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    await client.importBuild(POE1_XML, "new");
    const before = await currentBuild(client);

    const view = await client.inspectCalcs({ group_index: 0 });
    expect(view.stats["TotalDPS"]).toBe(before.stats["TotalDPS"]);
    await expect(client.inspectCalcs({ group_index: 3 })).rejects.toThrow("skill group 3");
    await expect(
      client.updateCalcsSkillChoices({ activeSkill: 2, choices: {}, groupIndex: 0 }),
    ).rejects.toThrow("active skill 2");

    const after = await currentBuild(client);
    expect([after.is_dirty, after.main_socket_group, after.stats]).toStrictEqual([
      false,
      before.main_socket_group,
      before.stats,
    ]);
  });
});

describe(IntegerStepInput, () => {
  it("commits typed values, resets cleared defaults so + steps properly, and reverts on failure", async () => {
    const onCommit = vi
      .fn<(value: number | null) => Promise<boolean>>()
      .mockResolvedValueOnce(true)
      .mockResolvedValueOnce(true)
      .mockResolvedValueOnce(true)
      .mockResolvedValueOnce(false)
      .mockResolvedValueOnce(false);
    const { rerender } = render(
      <IntegerStepInput ariaLabel="Skill Stages" value="5" onCommit={onCommit} />,
    );
    const input = screen.getByLabelText<HTMLInputElement>("Skill Stages");

    // Typed commit updates when parent prop updates.
    fireEvent.change(input, { target: { value: "8" } });
    fireEvent.blur(input);
    rerender(<IntegerStepInput ariaLabel="Skill Stages" value="8" onCommit={onCommit} />);
    await vi.waitFor(() => {
      expect(input.value).toBe("8");
    });

    // Clearing a field with a default resets to stored value so + steps from 8 to 9.
    fireEvent.change(input, { target: { value: "" } });
    fireEvent.blur(input);
    await vi.waitFor(() => {
      expect(input.value).toBe("8");
    });
    fireEvent.click(screen.getByRole("button", { name: "Increase Skill Stages" }));

    // Rejected typed and stepped commits revert back to stored value.
    fireEvent.change(input, { target: { value: "12" } });
    fireEvent.keyDown(input, { key: "Enter" });
    await vi.waitFor(() => {
      expect(input.value).toBe("8");
    });
    fireEvent.click(screen.getByRole("button", { name: "Increase Skill Stages" }));
    await vi.waitFor(() => {
      expect(input.value).toBe("8");
    });
    expect(onCommit.mock.calls).toStrictEqual([[8], [null], [9], [12], [9]]);
  });
});
