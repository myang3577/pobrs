// Inline objects in props keep the fixtures short.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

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
  StatDelta,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { GroupEnabledToggle } from "./GroupEnabledToggle";
import type { Mock } from "vitest";
import type { PreviewSkillEdit } from "../preview/skill-edit-preview";
import { SkillEditPreviewContext } from "../preview/skill-edit-preview";
import { SkillGroupCard } from "../SkillGroupCard";
import { gemRowTable } from "../../../testing/fixtures/gem-row";
import { stubRanker } from "../../../testing/test-support";

function makeGem(name: string, overrides: Partial<GemView> = {}): GemView {
  return {
    corruption: null,
    count: 1,
    enabled: true,
    err_msg: null,
    is_granted: false,
    is_support: false,
    level: 20,
    name_spec: name,
    quality: 0,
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
    item_sockets: null,
    label: "Main",
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot: "Weapon 1",
    socket_matches: [],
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
  game: Game = "poe1",
): void {
  const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <SkillGroupCard
      group={group}
      groupIndex={0}
      game={game}
      gems={READY_CATALOG}
      ranker={stubRanker(game)}
      slotImbuedElsewhere={false}
      onToggleGroup={noop}
      onToggleGem={noop}
      onSetFullDps={noop}
      onSetImbuedSupport={noop}
      onOptimiseSockets={noop}
      onUpdateGroup={onUpdateGroup}
      onAddGem={noop}
      onRemoveGem={noop}
      onReplaceGem={noop}
      onUpdateGem={noop}
    />,
  );
}

function renderGemRow(
  game: Game,
  gem: GemView,
  onUpdateGem: (input: UpdateGemInput) => Promise<boolean>,
): void {
  render(gemRowTable(gem, { game, groupIndex: 1, onUpdateGem }));
}

describe("gem row count", () => {
  it("edits the count of a skill gem and explains it", async () => {
    const onUpdateGem = vi
      .fn<(input: UpdateGemInput) => Promise<boolean>>()
      .mockResolvedValue(true);
    renderGemRow("poe1", makeGem("Pyroclast Mine", { count: 2 }), onUpdateGem);

    const count = screen.getByLabelText<HTMLInputElement>("Count of Pyroclast Mine");
    expect(count.value).toBe("2");
    expect(count.parentElement?.title).toContain("`count` integer value scales the DPS");
    expect(screen.queryByLabelText("Mines of Pyroclast Mine")).toBeNull();
    expect(screen.queryByLabelText("Stages of Pyroclast Mine")).toBeNull();
    expect(screen.queryByLabelText("Part of Pyroclast Mine")).toBeNull();

    fireEvent.change(count, { target: { value: "0" } });
    fireEvent.blur(count);
    await vi.waitFor(() => {
      expect(onUpdateGem).toHaveBeenCalledExactlyOnceWith({ count: 0, gemIndex: 0, groupIndex: 1 });
    });
  });

  it("is hidden on support gems and on Vaal gems with no enabled skill", () => {
    const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    renderGemRow("poe1", makeGem("Added Fire Damage Support", { is_support: true }), noop);
    expect(screen.queryByLabelText("Count of Added Fire Damage Support")).toBeNull();

    const vaal = [
      { enabled: false, name: "Vaal Grace" },
      { enabled: false, name: "Grace" },
    ];
    renderGemRow("poe2", makeGem("Vaal Grace", { vaal_skills: vaal }), noop);
    expect(screen.queryByLabelText("Count of Vaal Grace")).toBeNull();

    renderGemRow("poe2", makeGem("Ball Lightning"), noop);
    const count = screen.getByLabelText<HTMLInputElement>("Count of Ball Lightning");
    expect(count.parentElement?.title).toContain("`count` numeric value");
  });
});

describe("skillGroupCard settings", () => {
  it("edits the label and the slot of a PoE 1 group", async () => {
    const onUpdateGroup = vi
      .fn<(input: UpdateSkillGroupInput) => Promise<boolean>>()
      .mockResolvedValue(true);
    renderGroupCard(makeGroup(), onUpdateGroup);

    const label = screen.getByLabelText<HTMLInputElement>("Label of Main");
    expect([label.placeholder, label.maxLength]).toStrictEqual(["Label", 50]);
    fireEvent.change(label, { target: { value: "Bossing" } });
    fireEvent.blur(label);

    const slot = screen.getByLabelText<HTMLSelectElement>("Socketed in of Main");
    expect([...slot.options].slice(0, 5).map((option) => option.textContent)).toStrictEqual([
      "None",
      "Weapon 1",
      "Weapon 2",
      "Weapon 1 (Swap)",
      "Weapon 2 (Swap)",
    ]);
    expect(slot.title).toContain("Select the item in which this skill is socketed.");
    fireEvent.change(slot, { target: { value: "Weapon 1 Swap" } });
    fireEvent.change(slot, { target: { value: "" } });

    await vi.waitFor(() => {
      expect(onUpdateGroup.mock.calls).toStrictEqual([
        [{ groupIndex: 0, label: "Bossing" }],
        [{ groupIndex: 0, slot: "Weapon 1 Swap" }],
        [{ groupIndex: 0, slot: null }],
      ]);
    });
    expect(screen.queryByLabelText("Group count of Main")).toBeNull();
    expect(screen.queryByLabelText("Main active skill of Main")).toBeNull();
  });

  it("shows Count only on a granted group and keeps its slot", async () => {
    const onUpdateGroup = vi
      .fn<(input: UpdateSkillGroupInput) => Promise<boolean>>()
      .mockResolvedValue(true);
    renderGroupCard(makeGroup({ group_count: null, source: "Item:3:Wand" }), onUpdateGroup);

    expect(screen.getByLabelText<HTMLSelectElement>("Socketed in of Main").disabled).toBe(true);
    const groupCount = screen.getByLabelText<HTMLInputElement>("Group count of Main");
    expect(groupCount.value).toBe("1");
    fireEvent.change(groupCount, { target: { value: "4" } });
    fireEvent.blur(groupCount);
    await vi.waitFor(() => {
      expect(onUpdateGroup).toHaveBeenCalledExactlyOnceWith({ groupCount: 4, groupIndex: 0 });
    });
  });

  it("has no slot in PoE 2", () => {
    const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    renderGroupCard(makeGroup(), noop, "poe2");
    expect(screen.queryByLabelText("Socketed in of Main")).toBeNull();
    expect(screen.queryByLabelText("Slot of Main")).toBeNull();
  });

  it("shows Include in Full DPS checked only while the group is enabled", () => {
    const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    renderGroupCard(makeGroup({ enabled: false, include_in_full_dps: true }), noop);
    const fullDps = screen.getByLabelText<HTMLInputElement>("Include Main in Full DPS");
    expect(fullDps.checked).toBe(false);
    expect(screen.getByLabelText<HTMLInputElement>("Enable skill group Main").checked).toBe(false);
  });
});

describe("group Enabled toggle", () => {
  const LOSS: StatDelta = {
    after: 900,
    before: 1000,
    delta: -100,
    improved: false,
    line: "-100 Hit DPS",
    stat: "TotalDPS",
  };

  /** Renders the toggle of group 2 and hovers it. Returns the preview command. */
  function hoverToggle(game: Game, enabled: boolean): Mock<PreviewSkillEdit> {
    const load = vi.fn<PreviewSkillEdit>().mockResolvedValue([LOSS]);
    const onToggleGroup = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    render(
      <SkillEditPreviewContext value={{ load, loadGemLevel: undefined, revision: 1 }}>
        <GroupEnabledToggle
          game={game}
          enabled={enabled}
          groupIndex={2}
          groupTitle="Main"
          onToggleGroup={onToggleGroup}
        />
      </SkillEditPreviewContext>,
    );
    fireEvent.mouseEnter(screen.getByRole("checkbox", { name: "Enable skill group Main" }));
    return load;
  }

  it.each([
    [true, "Disabling this group will give you:"],
    [false, "Enabling this group will give you:"],
  ])("compares the stats of the toggle in PoE 2 (enabled: %s)", async (enabled, heading) => {
    const load = hoverToggle("poe2", enabled);
    const tooltip = await screen.findByRole("tooltip");
    expect(tooltip.textContent).toContain(heading);
    expect(tooltip.textContent).toContain("-100 Hit DPS");
    expect(load).toHaveBeenCalledWith({ group_index: 2, kind: "toggle_group" });
  });

  it("has no stat comparison in PoE 1", () => {
    const load = hoverToggle("poe1", true);
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(load).not.toHaveBeenCalled();
  });
});
