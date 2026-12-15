// Gems are mutable types that the rule rejects.

import type { GemOptions, SupportGemTypes } from "../../../../backend/types/gems";
import type { GemOption } from "../../../../backend/types";

/** The fields of a gem that the search reads. */
type SearchedGem = Pick<GemOption, "name" | "tags">;

/** The Gem Options of the build and its character level, which choose the gems to list. */
interface GemVisibility {
  readonly options: GemOptions;
  readonly characterLevel: number;
}

type ListedGem = Pick<GemOption, "is_exceptional" | "is_support" | "level_requirement" | "listing">;

/** Whether each choice of Show support gems lists a gem. */
const SUPPORT_TYPE_RULES: Readonly<Record<SupportGemTypes, (gem: ListedGem) => boolean>> = {
  ALL: () => true,
  EXCEPTIONAL: (gem) => gem.is_exceptional,
  LINEAGE: (gem) => !gem.is_support || gem.is_exceptional,
  NORMAL: (gem) => !(gem.is_support && gem.is_exceptional),
};

/**
 * Whether the Gem Options list `gem` (`GemSelectControl:PopulateGemList` and `FilterSupport`):
 * legacy gems only when asked, not the gems that the character level does not allow with Match
 * Character Level, and the support gems of the chosen kind. PoE 1 Exceptional lists exceptional
 * gems only. PoE 2 Lineage keeps every active gem.
 */
function isListed(gem: ListedGem, { characterLevel, options }: GemVisibility): boolean {
  if (gem.listing === "legacy" && !options.show_legacy_gems) {
    return false;
  }
  if (options.default_gem_level === "characterLevel" && gem.level_requirement > characterLevel) {
    return false;
  }
  return SUPPORT_TYPE_RULES[options.show_support_gem_types](gem);
}

const FIRST = 0;

/** Short names of gem tags. */
const TAG_ALIASES: ReadonlyMap<string, string> = new Map([
  ["active", "grants_active_skill"],
  ["aoe", "area"],
  ["dex", "dexterity"],
  ["int", "intelligence"],
  ["str", "strength"],
]);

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
function matchesTag(gem: SearchedGem, term: string): boolean {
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
function searchRank(gem: SearchedGem, query: string): number {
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

export { NO_MATCH, isListed, searchRank };
export type { GemVisibility };
