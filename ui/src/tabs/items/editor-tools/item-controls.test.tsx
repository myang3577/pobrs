// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props and callbacks in tests use standard Vitest mocks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The fixtures cover the component, the mock backend, and the IPC boundary.
/* oxlint-disable eslint/max-lines */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type {
  BuildItemView,
  BuildView,
  Game,
  ItemControlsMeta,
  RuneOption,
  SkillGroupView,
} from "../../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ItemControlHandlers } from "../ItemControls";
import { ItemControls } from "../ItemControls";
import { PoolItemEditor } from "../pool/PoolItemEditor";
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
    handlers: { handleSetItemModRange, handleSetItemRune, handleSetItemVariant },
  };
}

function makeSkillGroup(overrides: Partial<SkillGroupView> = {}): SkillGroupView {
  return {
    active_skill_gems: [0],
    active_skill_part_counts: [0],
    active_skills: ["Blasphemy"],
    enabled: true,
    gems: [],
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    label: "Aura Group",
    main_active_skill: 1,
    slot: "Body Armour",
    source: null,
    spirit_reservation_active: true,
    spirit_reserved_flat: 30,
    spirit_reserved_percent: 0,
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

function findItem(build: BuildView, itemId: number): BuildItemView {
  const item = build.all_items.find((entry) => entry.id === itemId);
  if (item === undefined) {
    throw new Error(`item ${itemId} is missing`);
  }
  return item;
}

/** A mock `PoE` 2 client with one pool item that has rune sockets, variants, and a roll. */
async function mockClientWithControlItem(): Promise<{
  readonly client: ReturnType<typeof createMockClient>;
  readonly itemId: number;
}> {
  const client = createMockClient();
  await client.loadGameData("poe2", "/mock/poe2");
  await client.importBuild("<PathOfBuilding2/>");
  const added = await client.addItem(CONTROL_ITEM_TEXT);
  const item = added.all_items.at(-1);
  if (item === undefined) {
    throw new Error("the added item is missing");
  }
  return { client, itemId: item.id };
}

async function mockPoe2BuildView(): Promise<BuildView> {
  const client = createMockClient();
  await client.loadGameData("poe2", "/mock/poe2");
  await client.importBuild("<PathOfBuilding2/>");
  const view = await client.getBuildView();
  if (view === undefined) {
    throw new Error("the mock build view is missing");
  }
  return view;
}

function skillGroupElement(game: Game, group: SkillGroupView): ReturnType<typeof SkillGroupCard> {
  const noop = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  return (
    <SkillGroupCard
      game={game}
      gems={NO_GEMS}
      group={group}
      groupIndex={0}
      ranker={{ buildRevision: 0, game, rank: createMockClient().rankSupportGems }}
      slotImbuedElsewhere={false}
      onAddGem={noop}
      onRemoveGem={noop}
      onRemoveGroup={noop}
      onSetFullDps={noop}
      onSetGemSkillPart={noop}
      onSetImbuedSupport={noop}
      onToggleGem={noop}
      onToggleGroup={noop}
      onUpdateGem={noop}
      onUpdateGroup={noop}
    />
  );
}

function renderControls(handlers: ItemControlHandlers): void {
  render(
    <ItemControls
      game="poe2"
      itemId={7}
      controls={makeControls()}
      runesCatalog={SAMPLE_RUNES}
      handlers={handlers}
    />,
  );
}

describe(ItemControls, () => {
  it("sockets and clears PoE 2 runes by socket index", () => {
    const { handlers, handleSetItemRune } = makeHandlers();
    render(
      <ItemControls
        game="poe2"
        itemId={7}
        controls={makeControls()}
        runesCatalog={SAMPLE_RUNES}
        handlers={handlers}
      />,
    );
    const socket1 = screen.getByLabelText<HTMLSelectElement>("Rune socket 1");
    expect(socket1.value).toBe("Desert Rune");
    fireEvent.change(socket1, { target: { value: "" } });
    expect(handleSetItemRune).toHaveBeenCalledWith(7, 0, null);
    fireEvent.change(screen.getByLabelText("Rune socket 2"), { target: { value: "Storm Rune" } });
    expect(handleSetItemRune).toHaveBeenCalledWith(7, 1, "Storm Rune");
  });

  it("switches the primary variant and notes preserved alternate variants", () => {
    const { handlers, handleSetItemVariant } = makeHandlers();
    render(
      <ItemControls
        game="poe2"
        itemId={7}
        controls={makeControls({ has_alt_variants: true })}
        runesCatalog={SAMPLE_RUNES}
        handlers={handlers}
      />,
    );
    expect(screen.getByText(/Alternate variant selections are preserved/u)).toBeDefined();
    fireEvent.change(screen.getByLabelText("Primary item variant"), { target: { value: "2" } });
    expect(handleSetItemVariant).toHaveBeenCalledWith(7, 2);
  });

  it("commits a mod-range slider on release, not on each change", () => {
    const { handlers, handleSetItemModRange } = makeHandlers();
    render(
      <ItemControls
        game="poe2"
        itemId={7}
        controls={makeControls()}
        runesCatalog={SAMPLE_RUNES}
        handlers={handlers}
      />,
    );
    const slider = screen.getByLabelText<HTMLInputElement>("Roll for +(40-80) to maximum Life");
    expect(screen.getByText("50%")).toBeDefined();
    fireEvent.change(slider, { target: { value: "80" } });
    expect(screen.getByText("80%")).toBeDefined();
    expect(handleSetItemModRange).not.toHaveBeenCalled();
    fireEvent.pointerUp(slider);
    expect(handleSetItemModRange).toHaveBeenCalledExactlyOnceWith(7, 2, 0.8);
  });

  it("sends one edit when release, key up, and blur follow before the edit resolves", () => {
    const { handlers, handleSetItemModRange } = makeHandlers();
    renderControls(handlers);
    const slider = screen.getByLabelText<HTMLInputElement>("Roll for +(40-80) to maximum Life");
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
    const slider = screen.getByLabelText<HTMLInputElement>("Roll for +(40-80) to maximum Life");
    fireEvent.change(slider, { target: { value: "80" } });
    fireEvent.pointerUp(slider);
    await act(async () => {
      await Promise.resolve();
    });
    fireEvent.blur(slider);
    expect(handleSetItemModRange).toHaveBeenCalledTimes(2);
  });

  it("marks grouped/versioned variants as raw-text-only and hides runes for PoE 1", () => {
    const { handlers } = makeHandlers();
    render(
      <ItemControls
        game="poe1"
        itemId={3}
        controls={makeControls({ rune_sockets: 2, uses_variant_groups: true })}
        runesCatalog={SAMPLE_RUNES}
        handlers={handlers}
      />,
    );
    expect(screen.queryByLabelText("Rune socket 1")).toBeNull();
    expect(screen.queryByLabelText("Primary item variant")).toBeNull();
    expect(screen.getByText(/Uses versioned or grouped variants/u)).toBeDefined();
  });

  it("preserves imported or incompatible current runes in the selector so they can be cleared", () => {
    const { handlers, handleSetItemRune } = makeHandlers();
    render(
      <ItemControls
        game="poe2"
        itemId={9}
        controls={makeControls({
          compatible_runes: ["Desert Rune"],
          rollable_mods: [],
          rune_sockets: 1,
          runes: ["Legacy Rune"],
          variant_options: [],
        })}
        runesCatalog={SAMPLE_RUNES}
        handlers={handlers}
      />,
    );
    const socket1 = screen.getByLabelText<HTMLSelectElement>("Rune socket 1");
    expect(socket1.value).toBe("Legacy Rune");
    fireEvent.change(socket1, { target: { value: "" } });
    expect(handleSetItemRune).toHaveBeenCalledWith(9, 0, null);
  });
});

const POOL_ITEM: BuildItemView = {
  controls: makeControls(),
  equipped_slot: null,
  id: 7,
  is_jewel: false,
  raw: CONTROL_ITEM_TEXT,
  title: "Ember Mantle",
  used_in_sets: [],
};

const EDITED_TEXT = `${CONTROL_ITEM_TEXT}\n+10 to Strength`;

const STRUCTURED_CONTROLS = [
  "Rune socket 1",
  "Primary item variant",
  "Roll for +(40-80) to maximum Life",
] as const;

function renderPoolEditor(handlers: ItemControlHandlers = makeHandlers().handlers): {
  readonly onSave: ReturnType<typeof vi.fn<(itemId: number, rawText: string) => Promise<boolean>>>;
  readonly onClose: ReturnType<typeof vi.fn<() => void>>;
} {
  const onSave = vi.fn<(itemId: number, rawText: string) => Promise<boolean>>();
  onSave.mockResolvedValue(true);
  const onClose = vi.fn<() => void>();
  render(
    <PoolItemEditor
      game="poe2"
      item={POOL_ITEM}
      runesCatalog={SAMPLE_RUNES}
      controlHandlers={handlers}
      onSave={onSave}
      onClose={onClose}
    />,
  );
  return { onClose, onSave };
}

function poolDraft(): HTMLTextAreaElement {
  return screen.getByLabelText<HTMLTextAreaElement>("Edit pool item text");
}

function controlsDisabled(): readonly boolean[] {
  return STRUCTURED_CONTROLS.map(
    (label) => screen.getByLabelText<HTMLInputElement | HTMLSelectElement>(label).disabled,
  );
}

describe(PoolItemEditor, () => {
  it("locks structured controls and keeps the draft while the raw text has unsaved edits", () => {
    renderPoolEditor();
    expect(controlsDisabled()).toStrictEqual([false, false, false]);
    fireEvent.change(poolDraft(), { target: { value: EDITED_TEXT } });
    // Browsers send no events from disabled controls, so no structured edit can refresh the text.
    expect(controlsDisabled()).toStrictEqual([true, true, true]);
    expect(screen.getByRole("status").textContent).toBe(
      "Save or discard raw text edits before using structured controls",
    );
    expect(poolDraft().value).toBe(EDITED_TEXT);
  });

  it("unlocks structured controls when the draft matches the saved text again", () => {
    renderPoolEditor();
    fireEvent.change(poolDraft(), { target: { value: EDITED_TEXT } });
    fireEvent.change(poolDraft(), { target: { value: CONTROL_ITEM_TEXT } });
    expect(controlsDisabled()).toStrictEqual([false, false, false]);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("locks the raw text while a structured edit is in flight", async () => {
    const { handlers, handleSetItemVariant } = makeHandlers();
    const pending: { resolve?: (applied: boolean) => void } = {};
    handleSetItemVariant.mockReturnValue(
      // oxlint-disable-next-line promise/avoid-new
      new Promise<boolean>((resolve) => {
        pending.resolve = resolve;
      }),
    );
    renderPoolEditor(handlers);
    fireEvent.change(screen.getByLabelText("Primary item variant"), { target: { value: "2" } });
    expect(handleSetItemVariant).toHaveBeenCalledExactlyOnceWith(7, 2);
    expect(poolDraft().disabled).toBe(true);
    expect(controlsDisabled()).toStrictEqual([true, true, true]);
    await act(async () => {
      pending.resolve?.(false);
      await Promise.resolve();
    });
    expect(poolDraft().disabled).toBe(false);
    expect(controlsDisabled()).toStrictEqual([false, false, false]);
  });

  it("saves the draft and closes the editor", async () => {
    const { onClose, onSave } = renderPoolEditor();
    fireEvent.change(poolDraft(), { target: { value: EDITED_TEXT } });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Save pool item" }));
      await Promise.resolve();
    });
    expect(onSave).toHaveBeenCalledExactlyOnceWith(7, EDITED_TEXT);
    expect(onClose).toHaveBeenCalledExactlyOnceWith();
  });
});

describe("mock backend item controls and undo", () => {
  it("lists runes for PoE 2 only", async () => {
    const { client } = await mockClientWithControlItem();
    const runes = await client.listRunes("poe2");
    expect(runes.map((rune) => rune.name)).toContain("Desert Rune");
    await expect(client.listRunes("poe1")).resolves.toStrictEqual([]);
  });

  it("sockets a rune and updates a roll by item ID", async () => {
    const { client, itemId } = await mockClientWithControlItem();
    const socketed = await client.setItemRune(itemId, 0, "Desert Rune");
    expect(findItem(socketed, itemId).controls.runes).toStrictEqual(["Desert Rune", null]);
    const rolled = await client.setItemModRange(itemId, 1, 1);
    expect(findItem(rolled, itemId).controls.rollable_mods[0]?.range).toBe(1);
  });

  it("switches the variant and undoes the switch", async () => {
    const { client, itemId } = await mockClientWithControlItem();
    const switched = await client.setItemVariant(itemId, 2);
    expect(findItem(switched, itemId).controls.selected_variant).toBe(2);
    const undone = await client.undoBuild();
    expect(findItem(undone, itemId).controls.selected_variant).toBe(1);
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
