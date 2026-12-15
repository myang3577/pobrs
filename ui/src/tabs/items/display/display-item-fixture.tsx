// Display item controls for tests, with neutral values for what a test does not check.

// Test fixtures mirror Rust Option<T> null payloads and IPC numbers; each test renders once.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-object-as-prop */
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, unicorn/no-null */

import type {
  DisplayItemView,
  Game,
  ItemControlsMeta,
  ItemCraftPatch,
  ItemCraftState,
  TreeGraphView,
} from "../../../backend/types";
import { guardControlHandlers, useExclusiveEdit } from "../editor-tools/item-edit-lock";
import { DisplayItemControls } from "./DisplayItemControls";
import type { ItemControlHandlers } from "../editor-tools/item-edit-lock";
import type { JSX } from "react";
import { vi } from "vitest";

type CraftEdit = (itemId: number, patch: ItemCraftPatch) => Promise<boolean>;

const NO_CONTROLS: ItemControlsMeta = {
  alt_variants: [],
  base_variant: null,
  compatible_runes: [],
  has_alt_variants: false,
  has_base_variants: false,
  rollable_mods: [],
  rune_sockets: 0,
  runes: [],
  selected_variant: null,
  uses_variant_groups: false,
  variant_options: [],
  version: null,
};

/** The craft state of a rare PoE 1 ring. */
function makeCraftState(overrides: Partial<ItemCraftState> = {}): ItemCraftState {
  return {
    affix_slots: [],
    anoint_slots: 0,
    anoints: [],
    base_lines: [],
    base_name: "Steel Ring",
    can_add_implicit: true,
    can_catalyst: true,
    can_corrupt: true,
    can_socket: true,
    catalyst: null,
    catalyst_quality: null,
    cluster: null,
    cluster_notable_positions: [],
    corrupted: false,
    enchant_slots: 0,
    foulborn: [],
    influence_options: ["Shaper", "Elder", "Warlord", "Hunter", "Crusader", "Redeemer"],
    influences: [],
    mods: [{ tag: "explicit", text: "+10 to Strength" }],
    name: "Doom Bite",
    quality: 10,
    rarity: "RARE",
    socket_limits: { abyssal: 0, new_color: "G", selectable: 4 },
    sockets: "R-G-B",
    synthesised: false,
    ...overrides,
  };
}

/** Control edits that do nothing, with `onUpdateCraft` for the crafting edits. */
function controlHandlers(onUpdateCraft: CraftEdit): ItemControlHandlers {
  return {
    handleAddItemImplicit: vi.fn<ItemControlHandlers["handleAddItemImplicit"]>(),
    handleApplyItemAffix: vi.fn<ItemControlHandlers["handleApplyItemAffix"]>(),
    handleCorruptItem: vi.fn<ItemControlHandlers["handleCorruptItem"]>(),
    handleEnchantItem: vi.fn<ItemControlHandlers["handleEnchantItem"]>(),
    handleSetItemAffixSlot: vi.fn<ItemControlHandlers["handleSetItemAffixSlot"]>(),
    handleSetItemModRange: vi.fn<ItemControlHandlers["handleSetItemModRange"]>(),
    handleSetItemRune: vi.fn<ItemControlHandlers["handleSetItemRune"]>(),
    handleSetItemVariant: vi.fn<ItemControlHandlers["handleSetItemVariant"]>(),
    handleSetItemVariantSlot: vi.fn<ItemControlHandlers["handleSetItemVariantSlot"]>(),
    handleUpdateItemCraft: onUpdateCraft,
  };
}

/** `handlers` that run one edit at a time with `run` when `locked`. */
function lockedHandlers(
  locked: boolean,
  handlers: ItemControlHandlers,
  run: (edit: () => Promise<boolean>) => Promise<boolean>,
): ItemControlHandlers {
  if (!locked) {
    return handlers;
  }
  return guardControlHandlers(handlers, run);
}

interface ControlsOptions {
  readonly game?: Game | undefined;
  readonly itemId?: number | undefined;
  readonly craft?: Partial<ItemCraftState> | undefined;
  readonly tree?: TreeGraphView | undefined;
  readonly onUpdateCraft: CraftEdit;
  /** Whether the controls run one edit at a time, as the display item panel runs them. */
  readonly locked?: boolean;
}

/** The display item controls of a rare ring. */
function TestControls(options: ControlsOptions): JSX.Element {
  const { runExclusive, saving } = useExclusiveEdit();
  const handlers = controlHandlers(options.onUpdateCraft);
  const locked = options.locked ?? true;
  const item: DisplayItemView = {
    controls: NO_CONTROLS,
    craft_state: makeCraftState(options.craft),
    equipped_slot: null,
    id: options.itemId ?? 7,
    raw: "Rarity: RARE\nDoom Bite\nSteel Ring",
    saved_id: null,
  };
  return (
    <DisplayItemControls
      game={options.game ?? "poe1"}
      loaded
      buildRevision={0}
      item={item}
      tree={options.tree}
      availableItemAffixes={undefined}
      anointRanking={undefined}
      runesCatalog={[]}
      disabled={locked && saving}
      handlers={lockedHandlers(locked, handlers, runExclusive)}
    />
  );
}

export { TestControls };
export type { CraftEdit };
