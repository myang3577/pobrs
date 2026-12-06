// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and skill group positions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { GemView, SkillGroupView } from "../backend/types";
import { POE1_XML, createDeferred, evaluatedBuild } from "../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { PersistentBuffs } from "./PersistentBuffs";
import { createElement } from "react";
import { isPersistentBuffGroup } from "./persistent-buffs";

function gem(name: string, isSupport = false): GemView {
  return {
    count: 1,
    enabled: true,
    is_support: isSupport,
    level: 20,
    name_spec: name,
    part_count: 0,
    quality: 0,
    skill_mine_count: null,
    skill_part: null,
    skill_stage_count: null,
  };
}

function group(gems: readonly GemView[], patch: Partial<SkillGroupView> = {}): SkillGroupView {
  return {
    active_skill_gems: [],
    active_skill_part_counts: [],
    active_skills: [],
    enabled: true,
    gems,
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    label: null,
    main_active_skill: 1,
    slot: null,
    source: null,
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
    ...patch,
  };
}

const BUFF_SKILLS: readonly SkillGroupView[] = [
  group([gem("Herald of Ash"), gem("Cleave")]),
  group([gem("Cleave"), gem("Melee Physical Damage", true)]),
  group([gem("Anger"), gem("Determination")], { enabled: false, label: "Auras" }),
  group([gem("War Banner")]),
  group([gem("Spark")], { spirit_reservation_active: true }),
  group([gem("Anger", true)]),
];

describe("persistent buff toggles", () => {
  it("matches aura, herald, banner, and Spirit groups other than the main skill", () => {
    expect(BUFF_SKILLS.map((entry, index) => isPersistentBuffGroup(entry, index, 2))).toStrictEqual(
      [true, false, true, true, true, false],
    );
    const single = [gem("Herald of Ice"), gem("Purity of Fire"), gem("Spark")].map((entry) =>
      group([entry]),
    );
    expect(single.map((entry) => isPersistentBuffGroup(entry, 0, 3))).toStrictEqual([
      true,
      true,
      false,
    ]);
    expect(single.map((entry) => isPersistentBuffGroup(entry, 0, 1))).toStrictEqual([
      false,
      false,
      false,
    ]);
  });

  it("toggles one skill group at a time and locks the toggles while it runs", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const gate = createDeferred<boolean>();
    const onToggleGroup = vi.fn<(index: number) => Promise<boolean>>(async () => gate.promise);
    render(
      createElement(PersistentBuffs, {
        build: { ...build, main_socket_group: 2, skills: BUFF_SKILLS },
        onToggleGroup,
      }),
    );
    const buffs = screen.getByRole("region", { name: "Persistent Buffs" });
    const toggles = within(buffs).getAllByRole<HTMLInputElement>("checkbox");
    expect(
      toggles.map((toggle) => [toggle.getAttribute("aria-label"), toggle.checked]),
    ).toStrictEqual([
      ["Toggle Herald of Ash, Cleave", true],
      ["Toggle Auras", false],
      ["Toggle War Banner", true],
      ["Toggle Spark", true],
    ]);

    fireEvent.click(within(buffs).getByLabelText("Toggle Auras"));
    fireEvent.click(within(buffs).getByLabelText("Toggle War Banner"));
    expect(onToggleGroup.mock.calls).toStrictEqual([[2]]);
    expect(within(buffs).getByLabelText<HTMLInputElement>("Toggle War Banner").disabled).toBe(true);

    gate.resolve(true);
    await vi.waitFor(() => {
      expect(within(buffs).getByLabelText<HTMLInputElement>("Toggle War Banner").disabled).toBe(
        false,
      );
    });
  });
});
