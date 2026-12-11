// Gems are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemColor, GemOption } from "../../backend/types";

type GemKind = "active" | "all" | "support";
type ColorFilter = GemColor | "all";

interface GemFilter {
  readonly query: string;
  readonly kind: GemKind;
  readonly color: ColorFilter;
  /** Whether to show the gems that the game does not drop any more. */
  readonly legacy: boolean;
}

/** The fields of a gem that the filter reads. */
type FilteredGem = Pick<GemOption, "color" | "listing" | "is_support" | "name" | "tags">;

const KIND_FILTERS: readonly GemKind[] = ["all", "active", "support"];

/** Gem colors that a user can filter by. Gems without a highest requirement have no filter. */
const COLOR_FILTERS: readonly ColorFilter[] = ["all", "str", "dex", "int"];

const FIRST = 0;

/** Short names of gem tags. */
const TAG_ALIASES: ReadonlyMap<string, string> = new Map([
  ["active", "grants_active_skill"],
  ["aoe", "area"],
  ["dex", "dexterity"],
  ["int", "intelligence"],
  ["str", "strength"],
]);

/** Text of a filter value in a list box. */
function filterLabel(value: ColorFilter | GemKind): string {
  const labels: Readonly<Record<ColorFilter | GemKind, string>> = {
    active: "Active",
    all: "All",
    dex: "Dex",
    int: "Int",
    none: "None",
    str: "Str",
    support: "Support",
  };
  return labels[value];
}

/** Whether the first letters of the words of `name` are `letters`, as `ctf` of Cold to Fire. */
function isAbbreviation(letters: string, name: string): boolean {
  const words = name.split(" ");
  return (
    words.length === letters.length &&
    words.every(
      (word, index) => /^[a-z]{2,}$/u.test(word) && word.startsWith(letters.charAt(index)),
    )
  );
}

/** Whether the gem has the tag `term`, or does not have the tag of a term such as `-aura`. */
function matchesTag(gem: FilteredGem, term: string): boolean {
  const excluded = term.startsWith("-");
  const name = term.replace(/^-/u, "");
  return gem.tags.includes(TAG_ALIASES.get(name) ?? name) !== excluded;
}

/** Positions of a gem in the results of a search. A lower position comes first. */
const TAG_RANK = 4;
const NO_MATCH = 5;

/**
 * Position by name: an exact name, an abbreviation, the start of the name, or a part of the name.
 */
function nameRank(name: string, term: string): number | undefined {
  const search = term.trimStart();
  const rank = [
    name === search,
    isAbbreviation(search, name),
    name.startsWith(search),
    ` ${name}`.includes(term),
  ].indexOf(true);
  return [rank].find((found) => found >= FIRST);
}

/**
 * Position of the gem in the results of a search: by its name, or else by a tag. `NO_MATCH` when
 * the search does not find the gem.
 *
 * The name comes before the first `:`. Each `:tag` after it must be a tag of the gem, and each
 * `:-tag` must not (`GemSelectControl.lua`, `BuildList`).
 */
function searchRank(gem: FilteredGem, query: string): number {
  const [term = "", ...tags] = query.toLowerCase().split(":");
  const rank = nameRank(gem.name.toLowerCase(), term);
  const required = tags.map((tag) => tag.replaceAll(/\s+/gu, "")).filter((tag) => tag !== "");
  if (rank !== undefined && required.every((tag) => matchesTag(gem, tag))) {
    return rank;
  }
  if (rank === undefined && matchesTag(gem, term.trim())) {
    return TAG_RANK;
  }
  return NO_MATCH;
}

/** The gems of the filter that its search finds, best match first. */
function filterGems<TGem extends FilteredGem>(
  gems: readonly TGem[],
  { color, kind, legacy, query }: GemFilter,
): readonly TGem[] {
  return gems
    .filter(
      (gem) =>
        (legacy || gem.listing !== "legacy") &&
        (kind === "all" || gem.is_support === (kind === "support")) &&
        (color === "all" || gem.color === color),
    )
    .map((gem) => ({ gem, rank: searchRank(gem, query) }))
    .filter(({ rank }) => rank < NO_MATCH)
    .toSorted((left, right) => left.rank - right.rank)
    .map(({ gem }) => gem);
}

export { COLOR_FILTERS, KIND_FILTERS, filterGems, filterLabel };
export type { GemFilter };
