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
import { isPersistentBuffGroup, persistentBuffGroups } from "./persistent-buffs";
import { PersistentBuffs } from "./PersistentBuffs";
import { createElement } from "react";

function gem(name: string, isSupport = false): GemView {
  return {
    corruption: null,
    count: 1,
    enabled: true,
    is_granted: false,
    is_support: isSupport,
    level: 20,
    name_spec: name,
    part_count: 0,
    quality: 0,
    skill_mine_count: null,
    skill_part: null,
    skill_stage_count: null,
    vaal_skills: [],
  };
}

function group(gems: readonly GemView[], patch: Partial<SkillGroupView> = {}): SkillGroupView {
  return {
    active_skill_gems: [],
    active_skill_part_counts: [],
    active_skills: [],
    display_label: "<No active skills>",
    enabled: true,
    gems,
    granted_by: null,
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    is_persistent_buff: false,
    label: null,
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot: null,
    source: null,
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
    weapon_sets: null,
    ...patch,
  };
}

const NOT_RESERVING = {
  spirit_reservation_active: true,
  spirit_reserved_flat: 0,
  spirit_reserved_percent: 0,
} as const;

const BUFF_SKILLS: readonly SkillGroupView[] = [
  group([gem("Herald of Ash"), gem("Cleave")]),
  group([gem("Cleave"), gem("Melee Physical Damage", true)]),
  group([gem("Anger"), gem("Determination")], { enabled: false, label: "Auras" }),
  group([gem("War Banner")]),
  group([gem("Spark")], NOT_RESERVING),
  group([gem("Anger", true)]),
  group([gem("Archmage")], {
    ...NOT_RESERVING,
    enabled: false,
    is_persistent_buff: true,
    label: "  ",
    optimise_sockets: "hidden",
    spirit_reservation_active: false,
  }),
  group([{ ...gem("Haste"), enabled: false }, gem("Spark")]),
  group([gem("Spark")], { ...NOT_RESERVING, spirit_reserved_percent: 15 }),
  group([gem("Flammability"), gem("Blasphemy Support", true)]),
];

describe("persistent buff toggles", () => {
  it("matches aura, herald, banner, and Spirit groups other than the main skill", () => {
    expect(BUFF_SKILLS.map((entry, index) => isPersistentBuffGroup(entry, index, 2))).toStrictEqual(
      [true, false, true, true, false, false, true, false, true, true],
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

  it("matches guards, Vaal auras, and PoE 2 Spirit buffs by name without game data", () => {
    const names = [
      "Molten Shell",
      "Steelskin",
      "Immortal Call",
      "Arcane Cloak",
      "Bone Armour",
      "Vaal Grace",
      "Vaal Impurity of Fire",
      "Blasphemy",
      "Overwhelming Presence",
      "Cast on Shock",
      "Charge Infusion",
      "Alchemist's Boon",
    ];
    const groups = names.map((name) => group([gem(name)]));
    expect(groups.filter((entry) => !isPersistentBuffGroup(entry, 0, 2))).toStrictEqual([]);
    const vaalSpell = group([gem("Vaal Fireball")]);
    expect(isPersistentBuffGroup(vaalSpell, 0, 2)).toBe(false);
  });

  it("labels a group by its enabled active gems when the label is blank", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const skills = [
      group([gem("Grace"), { ...gem("Cleave"), enabled: false }], { label: "" }),
      group([gem("Haste"), gem("Cleave")], { label: " Speed " }),
    ];
    const buffs = persistentBuffGroups({ ...build, main_socket_group: 3, skills });
    expect(buffs.map((entry) => entry.label)).toStrictEqual(["Grace", "Speed"]);
  });

  it("keeps an unchecked PoE 2 Spirit buff in the list", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const reserving = group([gem("Withering Mark")], {
      is_persistent_buff: true,
      optimise_sockets: "hidden",
      spirit_reservation_active: true,
      spirit_reserved_flat: 30,
      spirit_reserved_percent: 0,
    });
    const onToggleGroup = vi.fn<(index: number) => Promise<boolean>>().mockResolvedValue(true);
    const view = render(
      createElement(PersistentBuffs, {
        build: { ...build, main_socket_group: 2, skills: [reserving] },
        onToggleGroup,
      }),
    );
    expect(screen.getByLabelText<HTMLInputElement>("Toggle Withering Mark").checked).toBe(true);
    const unchecked = { ...reserving, ...NOT_RESERVING, enabled: false };
    view.rerender(
      createElement(PersistentBuffs, {
        build: { ...build, main_socket_group: 2, skills: [unchecked] },
        onToggleGroup,
      }),
    );
    expect(screen.getByLabelText<HTMLInputElement>("Toggle Withering Mark").checked).toBe(false);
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
      ["Toggle Archmage", false],
      ["Toggle Spark", true],
      ["Toggle Flammability", true],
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
