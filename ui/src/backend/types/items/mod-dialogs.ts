// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type { AffixType, ItemAffixPreviews } from "../affixes";
import type { BuildView } from "../index";

/** Enchantment lines for one source (`Eternal Labyrinth`, `Harvest`, etc.). */
interface EnchantmentSourceEntry {
  readonly source_id: string;
  readonly label: string;
  readonly lines: readonly string[];
}

/** Enchantments for one active skill on a `PoE` 1 Helmet. */
interface EnchantmentSkillGroup {
  readonly skill: string;
  readonly used_in_build: boolean;
  readonly sources: readonly EnchantmentSourceEntry[];
}

/** Structured enchantments for one `PoE` 1 item. */
interface ItemEnchantmentCatalog {
  readonly skills: readonly EnchantmentSkillGroup[];
  readonly sources: readonly EnchantmentSourceEntry[];
}

/** Which tab of the Corrupt dialog is being applied. */
type CorruptMode = "implicits" | "roll_ranges";

/** One selectable corruption or Scourge modifier option. */
interface CorruptModOption {
  readonly id: string;
  readonly group: string;
  readonly affix_type: AffixType;
  readonly label: string;
  readonly lines: readonly string[];
  readonly level: number;
}

/** Options for one source in the Corrupt dialog. */
interface CorruptSourceOptions {
  readonly source: string;
  readonly slot_count: number;
  readonly mods: readonly CorruptModOption[];
  readonly downside_mods: readonly CorruptModOption[];
  readonly implicits_locked: boolean;
}

/** One scalable active explicit modifier line for the Roll Ranges tab. */
interface CorruptRollRangeLine {
  readonly explicit_index: number;
  readonly current: number;
  readonly labels: readonly string[];
}

/** One roll range update in a `CorruptItemRequest`. */
interface CorruptRollRangeEdit {
  readonly explicit_index: number;
  readonly value: number;
}

/** Request to corrupt an item from the Corrupt Item / Corrupted Item dialog. */
interface CorruptItemRequest {
  readonly mode: CorruptMode;
  readonly source?: string | null | undefined;
  readonly affix_ids?: readonly string[];
  readonly roll_ranges?: readonly CorruptRollRangeEdit[];
}

/** Complete option data for the Corrupt Item / Corrupted Item dialog. */
interface ItemCorruptOptions {
  readonly can_roll_ranges: boolean;
  readonly default_source: string;
  readonly sources: readonly CorruptSourceOptions[];
  readonly roll_ranges: readonly CorruptRollRangeLine[];
}

/** Source identifier in the `PoE` 1 Add Implicit dialog. */
type ImplicitSourceId = "custom" | "eater" | "exarch" | "vestigial";

/** One selectable implicit modifier tier. */
interface ImplicitModOption {
  readonly id: string;
  readonly label: string;
  readonly lines: readonly string[];
  readonly unique_title?: string | null | undefined;
}

/** One group in the `Type:` drop-down (Exarch/Eater) or one ungrouped entry (Vestigial). */
interface ImplicitGroupOption {
  readonly label: string;
  readonly mods: readonly ImplicitModOption[];
}

/** One available source in the Add Implicit dialog. */
interface ImplicitSourceOptions {
  readonly id: ImplicitSourceId;
  readonly label: string;
  readonly groups: readonly ImplicitGroupOption[];
}

/** Complete option data for the `PoE` 1 Add Implicit dialog. */
interface ItemImplicitOptions {
  readonly sources: readonly ImplicitSourceOptions[];
}

/** Request to add an implicit modifier to a `PoE` 1 item. */
type AddImplicitRequest =
  | { readonly source: "custom"; readonly text: string }
  | { readonly source: "eater"; readonly mod_id: string }
  | { readonly source: "exarch"; readonly mod_id: string }
  | { readonly source: "vestigial"; readonly mod_id: string };

/** IPC commands for the Enchant Item, Corrupt Item, and Add Implicit dialogs. */
interface ItemModDialogCommands {
  itemEnchantments: (itemId: number) => Promise<ItemEnchantmentCatalog>;
  enchantItem: (itemId: number, slot: number, line: string | null) => Promise<BuildView>;
  enchantItemPreviews: (
    itemId: number,
    slot: number,
    lines: readonly string[],
  ) => Promise<ItemAffixPreviews>;
  itemCorruptOptions: (itemId: number) => Promise<ItemCorruptOptions>;
  corruptItem: (itemId: number, request: CorruptItemRequest) => Promise<BuildView>;
  corruptModPreviews: (
    itemId: number,
    source: string,
    affixIds: readonly string[],
  ) => Promise<ItemAffixPreviews>;
  corruptItemPreview: (itemId: number, request: CorruptItemRequest) => Promise<string>;
  itemImplicitOptions: (itemId: number) => Promise<ItemImplicitOptions>;
  addItemImplicit: (itemId: number, request: AddImplicitRequest) => Promise<BuildView>;
  implicitModPreviews: (
    itemId: number,
    source: ImplicitSourceId,
    modIds: readonly string[],
  ) => Promise<ItemAffixPreviews>;
}

export type {
  AddImplicitRequest,
  CorruptItemRequest,
  CorruptModOption,
  CorruptMode,
  CorruptRollRangeLine,
  CorruptSourceOptions,
  EnchantmentSkillGroup,
  EnchantmentSourceEntry,
  ImplicitGroupOption,
  ImplicitModOption,
  ImplicitSourceId,
  ImplicitSourceOptions,
  ItemCorruptOptions,
  ItemEnchantmentCatalog,
  ItemImplicitOptions,
  ItemModDialogCommands,
};
