// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, CalcsSkillTarget, SkillGroupView } from "../../../backend/types";
import type { MonsterLibrary, SkillChoices } from "../../../backend/types/skill-choices";
import { POE1_XML, evaluatedBuild } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { CalcsOptionValues } from "../sections/calcs-options";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import type { LoadGemStates } from "../../skills/group-header/SkillGroupTooltip";
import { ViewSkillDetailsCard } from "./ViewSkillDetailsCard";

const EMPTY_CHOICES: SkillChoices = {
  mines: null,
  minion: null,
  part: 1,
  parts: [],
  stages: null,
  stat_set: 1,
  stat_sets: [],
};

const EMPTY_STRINGS: Readonly<Record<string, string>> = {};
const EFFECTIVE_PLAYER: CalcsOptionValues = { mode: "effective", showMinion: false };
const EFFECTIVE_MINION: CalcsOptionValues = { mode: "effective", showMinion: true };

const EMPTY_CELLS = {
  hoveredCell: undefined,
  onClickCell: vi.fn<(cell: string, anchor: HTMLElement) => void>(),
  onHoverCell: vi.fn<(cell?: string, anchor?: HTMLElement) => void>(),
  pinnedCell: undefined,
};

interface RenderCardOverrides {
  readonly build: BuildView;
  readonly choices?: SkillChoices;
  readonly options?: CalcsOptionValues;
  readonly hasMinion?: boolean;
  readonly strings?: Readonly<Record<string, string>>;
  readonly loadGemStates?: LoadGemStates;
  readonly onUpdateChoices?: (input: CalcsSkillChoicesInput) => Promise<boolean>;
  readonly onCollapse?: (id: string, subsection: string, collapsed: boolean) => void;
  readonly onOpenLibrary?: (library: MonsterLibrary) => void;
}

function makeCardElement(overrides: RenderCardOverrides): ReturnType<typeof ViewSkillDetailsCard> {
  const onSelectGroup = vi.fn<(target: CalcsSkillTarget) => void>();
  const onChangeOptions = vi.fn<(options: CalcsOptionValues) => void>();
  const onCollapse =
    overrides.onCollapse ?? vi.fn<(id: string, subsection: string, collapsed: boolean) => void>();
  const onUpdateChoices =
    overrides.onUpdateChoices ??
    vi.fn<(input: CalcsSkillChoicesInput) => Promise<boolean>>().mockResolvedValue(true);
  const handleOpenLibrary = overrides.onOpenLibrary;
  return (
    <ViewSkillDetailsCard
      build={overrides.build}
      buildRevision={1}
      groupIndex={0}
      choices={overrides.choices ?? EMPTY_CHOICES}
      options={overrides.options ?? EFFECTIVE_PLAYER}
      hasMinion={overrides.hasMinion ?? false}
      strings={overrides.strings ?? EMPTY_STRINGS}
      search=""
      collapsed={false}
      cells={EMPTY_CELLS}
      loadGemStates={overrides.loadGemStates}
      onSelectGroup={onSelectGroup}
      onUpdateChoices={onUpdateChoices}
      onChangeOptions={onChangeOptions}
      onCollapse={onCollapse}
      onOpenLibrary={handleOpenLibrary}
    />
  );
}

function firstGroup(build: BuildView): SkillGroupView {
  const [first] = build.skills;
  if (first === undefined) {
    throw new Error("missing demo group");
  }
  return first;
}

function poe2WeaponGroup(
  base: SkillGroupView,
  sets: readonly [boolean, boolean, boolean],
): SkillGroupView {
  return {
    ...base,
    display_label: "Lightning Arrow",
    weapon_sets: {
      count: 2,
      fixed: null,
      sets: { set1: sets[0], set2: sets[1], set3: sets[2] },
      valid: [true, true, false],
    },
  };
}

describe(ViewSkillDetailsCard, () => {
  it("shows <No skills added yet> when the build has no skill groups and collapses via toggle", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const onCollapse = vi.fn<(id: string, subsection: string, collapsed: boolean) => void>();
    render(makeCardElement({ build: { ...base, skills: [] }, onCollapse }));

    const groupSelect = screen.getByLabelText<HTMLSelectElement>("Socket Group");
    expect([groupSelect.disabled, groupSelect.textContent]).toStrictEqual([
      true,
      "<No skills added yet>",
    ]);

    fireEvent.click(screen.getByRole("button", { name: "Collapse View Skill Details" }));
    expect(onCollapse).toHaveBeenCalledWith("SkillSelect", "ViewSkillDetails", true);
  });

  it("shows PoE 2 weapon-set label, Stat Set before Skill Part, and integer steppers", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const onUpdateChoices = vi
      .fn<(input: CalcsSkillChoicesInput) => Promise<boolean>>()
      .mockResolvedValue(true);
    const build: BuildView = {
      ...base,
      game: "poe2",
      skills: [poe2WeaponGroup(firstGroup(base), [true, false, false])],
      weapon_set_count: 2,
    };
    const choices: SkillChoices = {
      ...EMPTY_CHOICES,
      mines: 4,
      part: 1,
      parts: ["Hit", "Explosion"],
      stages: 2,
      stat_set: 1,
      stat_sets: ["Main Hit"],
    };

    render(makeCardElement({ build, choices, onUpdateChoices }));

    const statSet = screen.getByLabelText<HTMLSelectElement>("Stat Set");
    const skillPart = screen.getByLabelText<HTMLSelectElement>("Skill Part");
    const statSetBeforePart = Boolean(
      statSet.compareDocumentPosition(skillPart) & Node.DOCUMENT_POSITION_FOLLOWING,
    );
    expect([
      screen.getByText("Socket Group: Set 1:").textContent,
      statSet.disabled,
      statSetBeforePart,
    ]).toStrictEqual(["Socket Group: Set 1:", true, true]);

    fireEvent.click(screen.getByRole("button", { name: "Increase Skill Stages" }));
    expect(onUpdateChoices).toHaveBeenCalledWith({ choices: { stages: 3 }, groupIndex: 0 });

    fireEvent.click(screen.getByRole("button", { name: "Decrease Active Mines" }));
    expect(onUpdateChoices).toHaveBeenCalledWith({ choices: { mines: 3 }, groupIndex: 0 });
  });

  it("renders minion rows, library buttons, Calculation Mode tooltip, effect rows, and Socket Group hover tooltip", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const onOpenLibrary = vi.fn<(library: MonsterLibrary) => void>();
    const loadGemStates = vi.fn<LoadGemStates>().mockResolvedValue({
      active_skills: [],
      gems: [],
    });
    const choices: SkillChoices = {
      ...EMPTY_CHOICES,
      minion: {
        options: [],
        selected: null,
        skill: 1,
        skills: ["Default Attack"],
        source: "spectres",
        stat_set: 1,
        stat_sets: [],
      },
    };
    const strings = {
      "Minion.BuffList": "Determination",
      "Minion.CombatList": "Onslaught",
      "Minion.CurseList": "Vulnerability",
    };

    render(
      makeCardElement({
        build: base,
        choices,
        hasMinion: true,
        loadGemStates,
        onOpenLibrary,
        options: EFFECTIVE_MINION,
        strings,
      }),
    );

    fireEvent.mouseEnter(screen.getByLabelText("Socket Group"));
    expect(loadGemStates).toHaveBeenCalledWith(0);

    fireEvent.click(screen.getByRole("button", { name: "Manage Spectres..." }));
    expect(onOpenLibrary).toHaveBeenCalledWith("spectres");

    const mode = screen.getByLabelText<HTMLSelectElement>("Calculation Mode");
    expect({
      buffBtn: screen.getByRole("button", { name: "Aura and Buff Skills: Determination" })
        .textContent,
      combat: screen.getByText("Onslaught").textContent,
      curseBtn: screen.getByRole("button", { name: "Curses and Debuffs: Vulnerability" })
        .textContent,
      hasModeHelp: mode.title.includes("Unbuffed: No auras, buffs"),
      minionDisabled: screen.getByLabelText<HTMLSelectElement>("Minion Skill").disabled,
      minionText: screen.getByLabelText<HTMLSelectElement>("Minion").textContent,
      showMinionChecked: screen.getByLabelText<HTMLInputElement>("Show Minion Stats").checked,
    }).toStrictEqual({
      buffBtn: "Determination",
      combat: "Onslaught",
      curseBtn: "Vulnerability",
      hasModeHelp: true,
      minionDisabled: true,
      minionText: "<No spectres in build>",
      showMinionChecked: true,
    });

    // The breakdown of the list is the minion's, as its text.
    const buff = screen.getByRole("button", { name: "Aura and Buff Skills: Determination" });
    fireEvent.click(buff);
    expect(EMPTY_CELLS.onClickCell).toHaveBeenLastCalledWith("Minion.SkillBuffs", buff);
  });

  it("hides PoE 2 Spectre/Beast Library buttons when Show Minion Stats is checked", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const build: BuildView = { ...base, game: "poe2" };
    const onOpenLibrary = vi.fn<(library: MonsterLibrary) => void>();
    const choices: SkillChoices = {
      ...EMPTY_CHOICES,
      minion: {
        options: [{ id: "BeastA", name: "Companion Beast" }],
        selected: "BeastA",
        skill: 1,
        skills: ["Bite"],
        source: "beasts",
        stat_set: 1,
        stat_sets: ["Primary"],
      },
    };

    const { rerender } = render(
      makeCardElement({
        build,
        choices,
        hasMinion: true,
        onOpenLibrary,
        options: EFFECTIVE_PLAYER,
      }),
    );
    expect([
      screen.getByRole("button", { name: "Manage Beasts..." }).textContent,
      screen.getByLabelText<HTMLSelectElement>("Minion Skill Stat Set").disabled,
    ]).toStrictEqual(["Manage Beasts...", true]);

    rerender(
      makeCardElement({
        build,
        choices,
        hasMinion: true,
        onOpenLibrary,
        options: EFFECTIVE_MINION,
      }),
    );
    expect(screen.queryByRole("button", { name: "Manage Beasts..." })).toBeNull();
  });
});
