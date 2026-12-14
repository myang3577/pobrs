// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props and callbacks in tests use standard Vitest mocks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The fixtures cover the component, the mock backend, and the IPC boundary.
/* oxlint-disable eslint/max-lines */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import type {
  BuildView,
  DisplayItemView,
  Game,
  GroupGemStates,
  ItemControlsMeta,
  ItemCraftState,
  RuneOption,
  SkillGroupView,
} from "../../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DisplayItemControls } from "../display/DisplayItemControls";
import type { ItemControlHandlers } from "./item-edit-lock";
import { SkillGroupCard } from "../../skills/SkillGroupCard";
import { createIpcClient } from "../../../backend/ipc";
import { createMockClient } from "../../../backend/mock-backend";
import { parseBuildView } from "../../../backend/validate/build-view";
import { parseRuneOptions } from "../../../backend/validate/items";

const SAMPLE_RUNES: readonly RuneOption[] = [
  {
    name: "Desert Rune",
    slots: [{ bonded: [], kind: "Rune", lines: ["+12% to Fire Resistance"], slot: "armour" }],
  },
  {
    name: "Storm Rune",
    slots: [{ bonded: [], kind: "Rune", lines: ["+12% to Lightning Resistance"], slot: "armour" }],
  },
];

function makeControls(overrides: Partial<ItemControlsMeta> = {}): ItemControlsMeta {
  return {
    alt_variants: [],
    base_variant: null,
    compatible_runes: ["Desert Rune", "Storm Rune"],
    has_alt_variants: false,
    has_base_variants: false,
    rollable_mods: [
      {
        line_id: 2,
        range: 0.5,
        range_from_value: false,
        text: "+(40-80) to maximum Life",
        uses_legacy_mod_range: false,
      },
    ],
    rune_sockets: 2,
    runes: ["Desert Rune", null],
    selected_variant: 1,
    uses_variant_groups: false,
    variant_options: [
      { id: 1, label: "Fire" },
      { id: 2, label: "Cold" },
    ],
    version: null,
    ...overrides,
  };
}

function makeHandlers(): {
  readonly handlers: ItemControlHandlers;
  readonly handleSetItemModRange: ReturnType<
    typeof vi.fn<ItemControlHandlers["handleSetItemModRange"]>
  >;
  readonly handleSetItemRune: ReturnType<typeof vi.fn<ItemControlHandlers["handleSetItemRune"]>>;
  readonly handleSetItemVariant: ReturnType<
    typeof vi.fn<ItemControlHandlers["handleSetItemVariant"]>
  >;
} {
  const handleSetItemModRange = vi
    .fn<ItemControlHandlers["handleSetItemModRange"]>()
    .mockResolvedValue(true);
  const handleSetItemRune = vi
    .fn<ItemControlHandlers["handleSetItemRune"]>()
    .mockResolvedValue(true);
  const handleSetItemVariant = vi
    .fn<ItemControlHandlers["handleSetItemVariant"]>()
    .mockResolvedValue(true);
  return {
    handleSetItemModRange,
    handleSetItemRune,
    handleSetItemVariant,
    handlers: {
      handleAddItemImplicit: vi
        .fn<ItemControlHandlers["handleAddItemImplicit"]>()
        .mockResolvedValue(true),
      handleApplyItemAffix: vi
        .fn<ItemControlHandlers["handleApplyItemAffix"]>()
        .mockResolvedValue(true),
      handleCorruptItem: vi.fn<ItemControlHandlers["handleCorruptItem"]>().mockResolvedValue(true),
      handleEnchantItem: vi.fn<ItemControlHandlers["handleEnchantItem"]>().mockResolvedValue(true),
      handleSetItemAffixSlot: vi
        .fn<ItemControlHandlers["handleSetItemAffixSlot"]>()
        .mockResolvedValue(true),
      handleSetItemModRange,
      handleSetItemRune,
      handleSetItemVariant,
      handleSetItemVariantSlot: vi
        .fn<ItemControlHandlers["handleSetItemVariantSlot"]>()
        .mockResolvedValue(true),
      handleUpdateItemCraft: vi
        .fn<ItemControlHandlers["handleUpdateItemCraft"]>()
        .mockResolvedValue(true),
    },
  };
}

function makeSkillGroup(overrides: Partial<SkillGroupView> = {}): SkillGroupView {
  return {
    active_skill_gems: [0],
    active_skill_part_counts: [0],
    active_skills: ["Blasphemy"],
    enabled: true,
    gems: [],
    granted_by: null,
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    is_persistent_buff: false,
    label: "Aura Group",
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot: "Body Armour",
    source: null,
    spirit_reservation_active: true,
    spirit_reserved_flat: 30,
    spirit_reserved_percent: 0,
    weapon_sets: null,
    ...overrides,
  };
}

const NO_GEMS = { error: undefined, items: [], status: "ready" } as const;

const CONTROL_ITEM_TEXT = [
  "Rarity: UNIQUE",
  "Ember Mantle",
  "Expert Hexer's Robe",
  "Variant: Fire",
  "Variant: Cold",
  "Selected Variant: 1",
  "Sockets: S S",
  "Implicits: 0",
  "{variant:1}{range:0.5}+(40-80) to maximum Life",
  "{variant:2}{range:0.5}+(20-40) to Energy Shield",
].join("\n");

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

async function mockPoe2BuildView(): Promise<BuildView> {
  const client = createMockClient();
  await client.loadGameData("poe2", "/mock/poe2");
  await client.importBuild("<PathOfBuilding2/>", "new");
  const view = await client.getBuildView();
  if (view === undefined) {
    throw new Error("the mock build view is missing");
  }
  return view;
}

/** A ranker of the mock backend for a build with the Gem Options of a new build. */
function testRanker(game: Game): Parameters<typeof SkillGroupCard>[0]["ranker"] {
  const options = {
    default_gem_level: "normalMaximum",
    default_gem_quality: 0,
    show_legacy_gems: false,
    show_support_gem_types: "ALL",
    sort_gems_by_dps: true,
    sort_gems_by_dps_field: "CombinedDPS",
  } as const;
  return {
    buildRevision: 0,
    game,
    rank: createMockClient().rankGems,
    visibility: { characterLevel: 1, options },
  };
}

function skillGroupElement(game: Game, group: SkillGroupView): ReturnType<typeof SkillGroupCard> {
  const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  return (
    <SkillGroupCard
      game={game}
      gems={NO_GEMS}
      group={group}
      groupIndex={0}
      ranker={testRanker(game)}
      slotImbuedElsewhere={false}
      onAddGem={noop}
      onRemoveGem={noop}
      onRemoveGroup={noop}
      onOptimiseSockets={noop}
      onSetFullDps={noop}
      onSetGemSkillPart={noop}
      onSetImbuedSupport={noop}
      onToggleGem={noop}
      onToggleGroup={noop}
      onSetMain={noop}
      loadGemStates={vi
        .fn<() => Promise<GroupGemStates>>()
        .mockResolvedValue({ active_skills: [], gems: [] })}
      onUpdateGem={noop}
      onUpdateGroup={noop}
    />
  );
}

const CRAFT_STATE: ItemCraftState = {
  affix_slots: [],
  anoint_slots: 0,
  anoints: [],
  base_lines: [],
  base_name: "Expert Hexer's Robe",
  can_add_implicit: false,
  can_catalyst: false,
  can_corrupt: true,
  can_socket: true,
  catalyst: null,
  catalyst_quality: null,
  cluster: null,
  cluster_notable_positions: [],
  corrupted: false,
  enchant_slots: 0,
  foulborn: [],
  influence_options: [],
  influences: [],
  mods: [],
  name: "Ember Mantle",
  quality: null,
  rarity: "UNIQUE",
  sockets: "S S",
  synthesised: false,
};

/** The display item controls of item `id`, with neutral values for what a test does not check. */
function controlsOf(props: {
  readonly game: Game;
  readonly id: number;
  readonly controls: ItemControlsMeta;
  readonly handlers: ItemControlHandlers;
}): ReturnType<typeof DisplayItemControls> {
  const item: DisplayItemView = {
    controls: props.controls,
    craft_state: CRAFT_STATE,
    equipped_slot: null,
    id: props.id,
    raw: CONTROL_ITEM_TEXT,
    saved_id: null,
  };
  return (
    <DisplayItemControls
      game={props.game}
      loaded={false}
      buildRevision={0}
      item={item}
      tree={undefined}
      availableItemAffixes={undefined}
      anointRanking={undefined}
      runesCatalog={SAMPLE_RUNES}
      disabled={false}
      handlers={props.handlers}
    />
  );
}

function renderControls(handlers: ItemControlHandlers): void {
  render(controlsOf({ controls: makeControls(), game: "poe2", handlers, id: 7 }));
}

describe(DisplayItemControls, () => {
  it("sockets and clears PoE 2 runes by socket index", () => {
    const { handlers, handleSetItemRune } = makeHandlers();
    render(controlsOf({ controls: makeControls(), game: "poe2", handlers, id: 7 }));
    const socket1 = screen.getByLabelText<HTMLSelectElement>("Rune #1");
    expect(socket1.value).toBe("Desert Rune");
    fireEvent.change(socket1, { target: { value: "" } });
    expect(handleSetItemRune).toHaveBeenCalledWith(7, 0, null);
    fireEvent.change(screen.getByLabelText("Rune #2"), { target: { value: "Storm Rune" } });
    expect(handleSetItemRune).toHaveBeenCalledWith(7, 1, "Storm Rune");
  });

  it("switches the primary variant", () => {
    const { handlers, handleSetItemVariant } = makeHandlers();
    renderControls(handlers);
    fireEvent.change(screen.getByLabelText("Primary item variant"), { target: { value: "2" } });
    expect(handleSetItemVariant).toHaveBeenCalledWith(7, 2);
  });

  it("commits a mod-range slider on release, not on each change", () => {
    const { handlers, handleSetItemModRange } = makeHandlers();
    render(controlsOf({ controls: makeControls(), game: "poe2", handlers, id: 7 }));
    const line = screen.getByLabelText<HTMLSelectElement>("Modifier line");
    expect(line.selectedOptions[0]?.textContent).toBe("+(40-80) to maximum Life");
    const slider = screen.getByLabelText<HTMLInputElement>("Modifier roll");
    expect(slider.value).toBe("50");
    fireEvent.change(slider, { target: { value: "80" } });
    expect(slider.value).toBe("80");
    expect(handleSetItemModRange).not.toHaveBeenCalled();
    fireEvent.pointerUp(slider);
    expect(handleSetItemModRange).toHaveBeenCalledExactlyOnceWith(7, 2, 0.8);
  });

  it("sends one edit when release, key up, and blur follow before the edit resolves", () => {
    const { handlers, handleSetItemModRange } = makeHandlers();
    renderControls(handlers);
    const slider = screen.getByLabelText<HTMLInputElement>("Modifier roll");
    fireEvent.change(slider, { target: { value: "80" } });
    fireEvent.pointerUp(slider);
    fireEvent.keyUp(slider);
    fireEvent.blur(slider);
    expect(handleSetItemModRange).toHaveBeenCalledExactlyOnceWith(7, 2, 0.8);

    // A newer value while the first edit is pending is a new edit.
    fireEvent.change(slider, { target: { value: "90" } });
    fireEvent.blur(slider);
    expect(handleSetItemModRange).toHaveBeenLastCalledWith(7, 2, 0.9);
    expect(handleSetItemModRange).toHaveBeenCalledTimes(2);
  });

  it("sends a rejected roll again", async () => {
    const { handlers, handleSetItemModRange } = makeHandlers();
    handleSetItemModRange.mockResolvedValueOnce(false);
    renderControls(handlers);
    const slider = screen.getByLabelText<HTMLInputElement>("Modifier roll");
    fireEvent.change(slider, { target: { value: "80" } });
    fireEvent.pointerUp(slider);
    await act(async () => {
      await Promise.resolve();
    });
    fireEvent.blur(slider);
    expect(handleSetItemModRange).toHaveBeenCalledTimes(2);
  });

  it("hides the primary variant of a grouped item and hides runes for PoE 1", () => {
    const { handlers } = makeHandlers();
    render(
      controlsOf({
        controls: makeControls({ rune_sockets: 2, uses_variant_groups: true }),
        game: "poe1",
        handlers,
        id: 3,
      }),
    );
    expect(screen.queryByLabelText("Rune #1")).toBeNull();
    expect(screen.queryByLabelText("Primary item variant")).toBeNull();
  });

  it("preserves imported or incompatible current runes in the selector so they can be cleared", () => {
    const { handlers, handleSetItemRune } = makeHandlers();
    render(
      controlsOf({
        controls: makeControls({
          compatible_runes: ["Desert Rune"],
          rollable_mods: [],
          rune_sockets: 1,
          runes: ["Legacy Rune"],
          variant_options: [],
        }),
        game: "poe2",
        handlers,
        id: 9,
      }),
    );
    const socket1 = screen.getByLabelText<HTMLSelectElement>("Rune #1");
    expect(socket1.value).toBe("Legacy Rune");
    fireEvent.change(socket1, { target: { value: "" } });
    expect(handleSetItemRune).toHaveBeenCalledWith(9, 0, null);
  });
});

describe("skillGroupCard PoE 2 Spirit display", () => {
  it("shows flat, percent, combined, inactive, and unavailable states for PoE 2 only", () => {
    const { rerender } = render(
      skillGroupElement(
        "poe2",
        makeSkillGroup({ spirit_reserved_flat: 30, spirit_reserved_percent: 15 }),
      ),
    );
    expect(screen.getByText("Spirit: 30 + 15%")).toBeDefined();
    rerender(
      skillGroupElement(
        "poe2",
        makeSkillGroup({
          enabled: false,
          spirit_reservation_active: false,
          spirit_reserved_flat: 0,
          spirit_reserved_percent: 0,
        }),
      ),
    );
    expect(screen.getByText("Spirit: inactive")).toBeDefined();
    rerender(
      skillGroupElement(
        "poe2",
        makeSkillGroup({
          spirit_reservation_active: null,
          spirit_reserved_flat: null,
          spirit_reserved_percent: null,
        }),
      ),
    );
    expect(screen.getByText("Spirit: unavailable")).toBeDefined();
  });

  it("hides Spirit display on PoE 1", () => {
    render(
      skillGroupElement(
        "poe1",
        makeSkillGroup({
          spirit_reservation_active: null,
          spirit_reserved_flat: null,
          spirit_reserved_percent: null,
        }),
      ),
    );
    expect(screen.queryByText(/Spirit:/u)).toBeNull();
  });
});

describe("iPC boundary validators for runes, controls, and Spirit", () => {
  it("validates rune catalog payloads", () => {
    expect(parseRuneOptions(SAMPLE_RUNES, "list_runes")).toStrictEqual(SAMPLE_RUNES);
    expect(() => parseRuneOptions("bad", "list_runes")).toThrow("list_runes");
  });

  it("rejects a non-finite Spirit reservation", async () => {
    const valid = await mockPoe2BuildView();
    const skills = [{ ...valid.skills[0], spirit_reserved_flat: Number.POSITIVE_INFINITY }];
    expect(() => parseBuildView({ ...valid, skills }, "get_build_view")).toThrow(
      "spirit_reserved_flat",
    );
  });

  it("sends the item control commands over Tauri", async () => {
    const valid = await mockPoe2BuildView();
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValueOnce(SAMPLE_RUNES)
      .mockResolvedValue(valid);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const tauriClient = createIpcClient();
    await expect(tauriClient.listRunes("poe2")).resolves.toStrictEqual(SAMPLE_RUNES);
    await tauriClient.setItemRune(1, 0, "Desert Rune");
    await tauriClient.setItemVariant(1, 2);
    await tauriClient.setItemModRange(1, 3, 0.75);
    expect(invoke).toHaveBeenCalledWith("set_item_rune", {
      itemId: 1,
      runeName: "Desert Rune",
      socketIndex: 0,
    });
    expect(invoke).toHaveBeenCalledWith("set_item_variant", { itemId: 1, variant: 2 });
    expect(invoke).toHaveBeenCalledWith("set_item_mod_range", {
      itemId: 1,
      lineId: 3,
      value: 0.75,
    });
  });
});
