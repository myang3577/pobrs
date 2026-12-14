// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Gem indexes in fixtures read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock backend and IPC payloads use null for Rust Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  Game,
  GemOption,
  GemView,
  SkillGroupView,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { GemRow } from "../gem-row/GemRow";
import { SkillGroupCard } from "../SkillGroupCard";
import { noGemStates } from "../../../testing/fixtures/gems";
import { socketableSlots } from "../../../header/game-metadata";
import { stubRanker } from "../../../testing/test-support";

function makeGem(name: string, overrides: Partial<GemView> = {}): GemView {
  return {
    corruption: null,
    count: 1,
    enabled: true,
    is_granted: false,
    is_support: false,
    level: 20,
    name_spec: name,
    part_count: 0,
    quality: 0,
    skill_mine_count: null,
    skill_part: null,
    skill_stage_count: null,
    vaal_skills: [],
    ...overrides,
  };
}

function makeGroup(overrides: Partial<SkillGroupView> = {}): SkillGroupView {
  return {
    active_skill_gems: [0, 1],
    active_skill_part_counts: [0, 0],
    active_skills: ["Fireball", "Arc"],
    display_label: "Main",
    enabled: true,
    gems: [
      makeGem("Fireball"),
      makeGem("Arc"),
      makeGem("Added Fire Damage Support", { is_support: true }),
    ],
    granted_by: null,
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    is_persistent_buff: false,
    label: "Main",
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot: "Weapon 1",
    source: null,
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
    weapon_sets: null,
    ...overrides,
  };
}

const CATALOG_KINDS = {
  active: { default_level: 20, is_support: false, tags: ["spell"] },
  support: { default_level: 5, is_support: true, tags: ["support"] },
} as const;

/** A gem of the catalog of the gem browser. */
function catalogGem(name: string, skillId: string, kind: keyof typeof CATALOG_KINDS): GemOption {
  return {
    ...CATALOG_KINDS[kind],
    can_imbue: false,
    color: "int",
    gem_id: `Gems/${skillId}`,
    is_exceptional: false,
    level_requirement: 1,
    listing: "listed",
    name,
    skill_id: skillId,
  };
}

const SAMPLE_CATALOG: readonly GemOption[] = [
  catalogGem("Fireball", "Fireball", "active"),
  catalogGem("Arc", "Arc", "active"),
  catalogGem("Added Fire Damage Support", "AddedFireSupport", "support"),
];

const READY_CATALOG = { error: undefined, items: SAMPLE_CATALOG, status: "ready" } as const;

function renderGroupCard(
  group: SkillGroupView,
  onUpdateGroup: (input: UpdateSkillGroupInput) => Promise<boolean>,
): void {
  const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <SkillGroupCard
      group={group}
      groupIndex={0}
      game="poe1"
      gems={READY_CATALOG}
      ranker={stubRanker("poe1")}
      slotImbuedElsewhere={false}
      onToggleGroup={noop}
      onSetMain={noop}
      loadGemStates={noGemStates}
      onToggleGem={noop}
      onSetFullDps={noop}
      onSetImbuedSupport={noop}
      onRemoveGroup={noop}
      onOptimiseSockets={noop}
      onUpdateGroup={onUpdateGroup}
      onAddGem={noop}
      onRemoveGem={noop}
      onUpdateGem={noop}
      onSetGemSkillPart={noop}
    />,
  );
}

function renderGemRow(
  game: Game,
  gem: GemView,
  onUpdateGem: (input: UpdateGemInput) => Promise<boolean>,
): void {
  const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <ul>
      <GemRow
        game={game}
        gem={gem}
        groupIndex={1}
        gemIndex={0}
        onToggleGem={noop}
        onUpdateGem={onUpdateGem}
        onSetGemSkillPart={noop}
        onRemoveGem={noop}
      />
    </ul>,
  );
}

const NON_SOCKETABLE_SLOT = /^(?:Flask|Charm|Graft)/u;
const POE1_EXCLUDED_SLOT = /^(?:Flask|Charm|Graft)|Set 3$/u;

describe(socketableSlots, () => {
  it("lists socketable slots with Set 3 only for PoE 2 and without consumables", () => {
    const poe1 = socketableSlots("poe1");
    expect(poe1).toStrictEqual(
      expect.arrayContaining(["Weapon 1 Swap", "Weapon 2 Swap", "Ring 3", "Belt"]),
    );
    expect(poe1.filter((slot) => POE1_EXCLUDED_SLOT.test(slot))).toStrictEqual([]);
    const poe2 = socketableSlots("poe2");
    expect(poe2).toStrictEqual(expect.arrayContaining(["Weapon 1 Set 3", "Weapon 2 Set 3"]));
    expect(poe2.filter((slot) => NON_SOCKETABLE_SLOT.test(slot))).toStrictEqual([]);
  });
});

describe("gemRow calc controls", () => {
  it("edits count, mine count, and stage count and clears optional fields to null", async () => {
    const onUpdateGem = vi
      .fn<(input: UpdateGemInput) => Promise<boolean>>()
      .mockResolvedValue(true);
    renderGemRow(
      "poe1",
      makeGem("Pyroclast Mine", { count: 2, skill_mine_count: 5, skill_stage_count: 4 }),
      onUpdateGem,
    );

    const count = screen.getByLabelText<HTMLInputElement>("Count of Pyroclast Mine");
    const mines = screen.getByLabelText<HTMLInputElement>("Mines of Pyroclast Mine");
    const stages = screen.getByLabelText<HTMLInputElement>("Stages of Pyroclast Mine");
    expect([count.value, mines.value, stages.value]).toStrictEqual(["2", "5", "4"]);

    fireEvent.change(count, { target: { value: "0" } });
    fireEvent.blur(count);
    fireEvent.change(mines, { target: { value: "" } });
    fireEvent.blur(mines);
    fireEvent.change(stages, { target: { value: "7" } });
    fireEvent.keyDown(stages, { key: "Enter" });

    await vi.waitFor(() => {
      expect(onUpdateGem.mock.calls).toStrictEqual([
        [{ count: 0, gemIndex: 0, groupIndex: 1 }],
        [{ gemIndex: 0, groupIndex: 1, skillMineCount: null }],
        [{ gemIndex: 0, groupIndex: 1, skillStageCount: 7 }],
      ]);
    });
  });

  it("hides mines and stages on support gems and hides mines for PoE 2", () => {
    const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    renderGemRow("poe1", makeGem("Added Fire Damage Support", { is_support: true }), noop);
    expect(screen.queryByLabelText("Mines of Added Fire Damage Support")).toBeNull();
    expect(screen.queryByLabelText("Stages of Added Fire Damage Support")).toBeNull();
    expect(screen.queryByLabelText("Count of Added Fire Damage Support")).not.toBeNull();

    renderGemRow("poe2", makeGem("Ball Lightning"), noop);
    expect(screen.queryByLabelText("Mines of Ball Lightning")).toBeNull();
    expect(screen.queryByLabelText("Stages of Ball Lightning")).not.toBeNull();
  });
});

describe("skillGroupCard calc controls", () => {
  it("edits label, slot, group count, and main active skill", async () => {
    const onUpdateGroup = vi
      .fn<(input: UpdateSkillGroupInput) => Promise<boolean>>()
      .mockResolvedValue(true);
    renderGroupCard(makeGroup({ group_count: 3 }), onUpdateGroup);

    const label = screen.getByLabelText<HTMLInputElement>("Label of Main");
    fireEvent.change(label, { target: { value: "Bossing" } });
    fireEvent.blur(label);

    const slot = screen.getByLabelText<HTMLSelectElement>("Slot of Main");
    expect(
      ["Flask 1", "Weapon 1 Set 3", "Weapon 2 Set 3"].filter((name) =>
        [...slot.options].some((option) => option.value === name),
      ),
    ).toStrictEqual([]);
    fireEvent.change(slot, { target: { value: "Weapon 1 Swap" } });

    const groupCount = screen.getByLabelText<HTMLInputElement>("Group count of Main");
    fireEvent.change(groupCount, { target: { value: "" } });
    fireEvent.blur(groupCount);

    const mainActive = screen.getByLabelText<HTMLSelectElement>("Main active skill of Main");
    expect([...mainActive.options].map((option) => option.textContent)).toStrictEqual([
      "1: Fireball",
      "2: Arc",
    ]);
    fireEvent.change(mainActive, { target: { value: "2" } });

    await vi.waitFor(() => {
      expect(onUpdateGroup.mock.calls).toStrictEqual([
        [{ groupIndex: 0, label: "Bossing" }],
        [{ groupIndex: 0, slot: "Weapon 1 Swap" }],
        [{ groupCount: null, groupIndex: 0 }],
        [{ groupIndex: 0, mainActiveSkill: 2 }],
      ]);
    });
  });

  it("renders backend active_skills for a single Vaal gem and selects index 2", async () => {
    const onUpdateGroup = vi
      .fn<(input: UpdateSkillGroupInput) => Promise<boolean>>()
      .mockResolvedValue(true);
    renderGroupCard(
      makeGroup({
        active_skills: ["Vaal Fireball", "Fireball"],
        gems: [makeGem("Vaal Fireball")],
      }),
      onUpdateGroup,
    );

    const mainActive = screen.getByLabelText<HTMLSelectElement>("Main active skill of Main");
    expect([...mainActive.options].map((option) => option.textContent)).toStrictEqual([
      "1: Vaal Fireball",
      "2: Fireball",
    ]);
    fireEvent.change(mainActive, { target: { value: "2" } });

    await vi.waitFor(() => {
      expect(onUpdateGroup).toHaveBeenCalledExactlyOnceWith({ groupIndex: 0, mainActiveSkill: 2 });
    });
  });

  it("hides main active selector for single-active groups and disables slot on item groups", () => {
    const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    renderGroupCard(
      makeGroup({
        active_skills: ["Fireball"],
        gems: [makeGem("Fireball"), makeGem("Added Fire Damage Support", { is_support: true })],
        source: "Item:3:Wand",
      }),
      noop,
    );

    expect(screen.queryByLabelText("Main active skill of Main")).toBeNull();
    expect(screen.getByLabelText<HTMLSelectElement>("Slot of Main").disabled).toBe(true);
  });
});
