// The sources and the modifier entries of upstream "Add Modifier to Item"
// (`ItemsTabClass:AddCustomModifierToDisplayItem`).

import type {
  AffixGroupOption,
  AffixQuery,
  AffixSource,
  AffixTierOption,
  AffixType,
  Game,
} from "../../../../../backend/types";
import { BASE_POOLS } from "../affix/affix-slots";

/** A source of the dialog: a crafting source, the prefix or suffix pool, or a custom line. */
type ModifierSourceId = AffixSource | "custom" | "prefix" | "suffix";

interface ModifierSource {
  readonly id: ModifierSourceId;
  readonly label: string;
}

/** A modifier of the drop-down: one tier of an affix group. */
interface ModifierEntry {
  readonly group: AffixGroupOption;
  readonly tier: AffixTierOption;
  readonly label: string;
}

/** The crafting sources of each game, in upstream order, with upstream labels. */
const CRAFT_SOURCES: Readonly<Record<Game, readonly ModifierSource[]>> = {
  poe1: [
    { id: "master", label: "Crafting Bench" },
    { id: "essence", label: "Essence" },
    { id: "veiled", label: "Veiled" },
    { id: "beastcraft", label: "Beastcraft" },
    { id: "necropolis", label: "Necropolis" },
    { id: "fossil", label: "Fossil" },
    { id: "delve", label: "Delve Drop-restricted" },
    { id: "incursion", label: "Incursion Drop-restricted" },
  ],
  poe2: [
    { id: "essence", label: "Essence" },
    { id: "desecrated", label: "Desecrated" },
    { id: "rune_influenced", label: "Rune-Influenced" },
    { id: "emotion", label: "Emotion" },
  ],
};

const AFFIX_POOLS: readonly ModifierSource[] = [
  { id: "prefix", label: "Prefix" },
  { id: "suffix", label: "Suffix" },
];

const CUSTOM: ModifierSource = { id: "custom", label: "Custom" };

/**
 * The sources of an item that has modifiers of `available`, in upstream order. A crafted item
 * gets its prefixes and suffixes from its affix drop-downs, so it has no Prefix or Suffix source.
 */
function modifierSources(
  game: Game,
  available: readonly AffixSource[],
  crafted: boolean,
): readonly ModifierSource[] {
  const crafts = CRAFT_SOURCES[game].filter((source) =>
    available.some((entry) => entry === source.id),
  );
  let pools: readonly ModifierSource[] = [];
  if (!crafted && available.some((source) => BASE_POOLS.has(source))) {
    pools = AFFIX_POOLS;
  }
  if (game === "poe1") {
    return [...crafts, ...pools, CUSTOM];
  }
  return [...pools, ...crafts, CUSTOM];
}

/** The affix pool query of a source. The whole pool lists the sources of the item. */
function sourceQuery(source: ModifierSourceId | undefined): AffixQuery {
  if (source === undefined || source === "custom") {
    return {};
  }
  if (source === "prefix" || source === "suffix") {
    return { affix_type: source };
  }
  return { source };
}

function typeLabel(affixType: AffixType): string {
  if (affixType === "prefix") {
    return "Prefix";
  }
  if (affixType === "suffix") {
    return "Suffix";
  }
  return affixType;
}

/** The upstream label of a modifier of `source`. */
function entryLabel(
  source: ModifierSourceId,
  group: AffixGroupOption,
  tier: AffixTierOption,
): string {
  const lines = tier.lines.join("/");
  if (source === "prefix" || source === "suffix") {
    return `${tier.affix_name}   [${lines}]`;
  }
  if (source === "essence") {
    return `${tier.affix_name}   [${lines}] (${typeLabel(group.affix_type)})`;
  }
  return `${lines} (${typeLabel(group.affix_type)})`;
}

/** The modifiers of `source` in `groups`, one for each tier. */
function modifierEntries(
  source: ModifierSourceId,
  groups: readonly AffixGroupOption[],
): readonly ModifierEntry[] {
  const fromSource = groups.filter((group) => {
    if (source === "prefix" || source === "suffix") {
      return group.affix_type === source && BASE_POOLS.has(group.source);
    }
    return group.source === source;
  });
  return fromSource.flatMap((group) =>
    group.tiers.map((tier) => ({ group, label: entryLabel(source, group, tier), tier })),
  );
}

/** The tag of the lines that a modifier adds: bench crafts are crafted, the others custom. */
function entryTag(group: AffixGroupOption): string | undefined {
  if (group.source === "master" || group.source === "desecrated") {
    return undefined;
  }
  return "custom";
}

export { entryTag, modifierEntries, modifierSources, sourceQuery };
export type { ModifierEntry, ModifierSource, ModifierSourceId };
