// Filters of the item databases, matching upstream `ItemDBControl.lua` for PoE 1 and PoE 2.

import type { Game, UniqueItemOption } from "../../../backend/types";
import { catalogItemMatchesSlot } from "./unique-items";
import { itemModifierText } from "../card/item-display";

type SearchMode = "anywhere" | "modifiers" | "names";
type RequirementFilter = "any" | "attributes" | "level" | "useable";
type SourceFilter =
  | "any"
  | "boss"
  | "core"
  | "corruption"
  | "obtainable"
  | "unobtainable"
  | "upgraded"
  | "vendor";

interface UniqueFilters {
  readonly query: string;
  readonly searchMode: SearchMode;
  /** An item type, a group of item types, or an empty text for any type. */
  readonly itemType: string;
  /** Upstream filter slot (filter only), or empty for any slot. */
  readonly slot: string;
  /** A league, {@link NO_LEAGUE}, or an empty text for any league. */
  readonly league: string;
  readonly requirement: RequirementFilter;
  readonly source: SourceFilter;
}

/** What the character can use. */
interface CharacterLimits {
  readonly level: number;
  readonly strength: number;
  readonly dexterity: number;
  readonly intelligence: number;
}

interface FilterOption<TValue> {
  readonly value: TValue;
  readonly label: string;
}

const NO_LEAGUE = "No league";
const NOT_OBTAINABLE = "No longer obtainable";
const RACE_LEAGUE = "Race Events";

const POE1_SLOT_FILTERS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring",
  "Belt",
  "Jewel",
  "Flask",
  "Graft 1",
  "Graft 2",
  "Head",
  "Body",
  "Arm",
  "Leg",
];

const POE2_SLOT_FILTERS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring",
  "Belt",
  "Jewel",
];

/** Fixed slot filter choices matching upstream `ItemDBControl.lua` per game. */
function slotFiltersForGame(game: Game): readonly string[] {
  if (game === "poe2") {
    return POE2_SLOT_FILTERS;
  }
  return POE1_SLOT_FILTERS;
}

const SEARCH_MODES: readonly FilterOption<SearchMode>[] = [
  { label: "Anywhere", value: "anywhere" },
  { label: "Names", value: "names" },
  { label: "Modifiers", value: "modifiers" },
];

const REQUIREMENTS: readonly FilterOption<RequirementFilter>[] = [
  { label: "Any requirements", value: "any" },
  { label: "Current level", value: "level" },
  { label: "Current attributes", value: "attributes" },
  { label: "Current useable", value: "useable" },
];

const BASE_SOURCES: readonly FilterOption<SourceFilter>[] = [
  { label: "Obtainable", value: "obtainable" },
  { label: "Any source", value: "any" },
  { label: "Unobtainable", value: "unobtainable" },
  { label: "Vendor Recipe", value: "vendor" },
  { label: "Upgraded", value: "upgraded" },
  { label: "Boss Item", value: "boss" },
  { label: "Corruption", value: "corruption" },
];

const POE1_SOURCES: readonly FilterOption<SourceFilter>[] = [
  ...BASE_SOURCES,
  { label: "Core Drop Pool", value: "core" },
];

/** Obtainable filter choices per game. PoE 2 omits Core Drop Pool (`ItemDBControl.lua:59`). */
function sourcesForGame(game: Game): readonly FilterOption<SourceFilter>[] {
  if (game === "poe2") {
    return BASE_SOURCES;
  }
  return POE1_SOURCES;
}

const ARMOUR_TYPES: ReadonlySet<string> = new Set([
  "Body Armour",
  "Boots",
  "Focus",
  "Gloves",
  "Helmet",
  "Shield",
]);
const JEWELLERY_TYPES: ReadonlySet<string> = new Set(["Amulet", "Belt", "Ring"]);
const ONE_HANDED_MELEE: ReadonlySet<string> = new Set(["Claw", "Dagger", "Flail", "Spear"]);

const TYPE_GROUPS: Readonly<Record<string, (game: Game, itemType: string) => boolean>> = {
  Armour: (_game, itemType) => ARMOUR_TYPES.has(itemType),
  Jewellery: (_game, itemType) => JEWELLERY_TYPES.has(itemType),
  "One Handed Melee": (game, itemType) =>
    itemType.startsWith("One Hand") ||
    ONE_HANDED_MELEE.has(itemType) ||
    (game === "poe1" && itemType === "Sceptre"),
  "Two Handed Melee": (_game, itemType) => itemType.startsWith("Two Hand") || itemType === "Staff",
};

const INITIAL_FILTERS: UniqueFilters = {
  itemType: "",
  league: "",
  query: "",
  requirement: "any",
  searchMode: "anywhere",
  slot: "",
  source: "obtainable",
};

function searchedText(item: UniqueItemOption, mode: SearchMode): string {
  if (mode === "names") {
    return `${item.name}, ${item.base_name}`;
  }
  if (mode === "modifiers") {
    return itemModifierText(item.raw);
  }
  return `${item.name}, ${item.base_name}, ${item.item_type}\n${item.raw}`;
}

/** Each text between `|` in the query is enough for a match. */
function matchesQuery(item: UniqueItemOption, { query, searchMode }: UniqueFilters): boolean {
  if (query.trim() === "") {
    return true;
  }
  const text = searchedText(item, searchMode).toLowerCase();
  return query
    .toLowerCase()
    .split("|")
    .map((part) => part.trim())
    .some((part) => part !== "" && text.includes(part));
}

function matchesType(game: Game, item: UniqueItemOption, itemType: string): boolean {
  const group = TYPE_GROUPS[itemType];
  if (group !== undefined) {
    return group(game, item.item_type);
  }
  return itemType === "" || item.item_type === itemType;
}

function leaguesOf(item: UniqueItemOption): readonly string[] {
  return (item.league ?? "")
    .split(",")
    .map((league) => league.trim())
    .filter((league) => league !== "");
}

function matchesLeague(item: UniqueItemOption, league: string): boolean {
  if (league === NO_LEAGUE) {
    return item.league === null;
  }
  return league === "" || leaguesOf(item).includes(league);
}

const SOURCE_RULES: Readonly<Record<SourceFilter, (item: UniqueItemOption) => boolean>> = {
  any: () => true,
  boss: ({ source }) => source?.includes("Drops from unique") === true,
  core: ({ source }) => source === null,
  corruption: ({ source }) => source?.includes("Vaal Orb") === true,
  obtainable: ({ league, source }) => source !== NOT_OBTAINABLE && league !== RACE_LEAGUE,
  unobtainable: ({ league, source }) => source === NOT_OBTAINABLE || league === RACE_LEAGUE,
  upgraded: ({ source }) => source?.includes("Upgraded from") === true,
  vendor: ({ source }) => source === "Vendor Recipe",
};

function matchesRequirement(
  item: UniqueItemOption,
  requirement: RequirementFilter,
  limits: CharacterLimits,
): boolean {
  const hasLevel = item.req_level <= limits.level;
  const hasAttributes =
    item.req_str <= limits.strength &&
    item.req_dex <= limits.dexterity &&
    item.req_int <= limits.intelligence;
  return {
    any: true,
    attributes: hasAttributes,
    level: hasLevel,
    useable: hasLevel && hasAttributes,
  }[requirement];
}

/** The items that pass each active filter. */
function filterUniques(
  uniques: readonly UniqueItemOption[],
  filters: UniqueFilters,
  character: CharacterLimits & { readonly game: Game },
): readonly UniqueItemOption[] {
  const { game } = character;
  return uniques.filter(
    (item) =>
      catalogItemMatchesSlot(game, filters.slot, item) &&
      matchesType(game, item, filters.itemType) &&
      matchesLeague(item, filters.league) &&
      SOURCE_RULES[filters.source](item) &&
      matchesRequirement(item, filters.requirement, character) &&
      matchesQuery(item, filters),
  );
}

function sortedSet(values: readonly string[]): readonly string[] {
  return [...new Set(values)].toSorted();
}

/** The groups of item types, then the item types of `items`. */
function typeOptionsOf(items: readonly { readonly item_type: string }[]): readonly string[] {
  return [...Object.keys(TYPE_GROUPS), ...sortedSet(items.map((item) => item.item_type))];
}

/** The leagues that have uniques, after the choice of no league. */
function leagueOptionsOf(uniques: readonly UniqueItemOption[]): readonly string[] {
  return [NO_LEAGUE, ...sortedSet(uniques.flatMap((item) => leaguesOf(item)))];
}

export {
  INITIAL_FILTERS,
  REQUIREMENTS,
  SEARCH_MODES,
  filterUniques,
  leagueOptionsOf,
  slotFiltersForGame,
  sourcesForGame,
  typeOptionsOf,
};
export type { CharacterLimits, FilterOption, UniqueFilters };
