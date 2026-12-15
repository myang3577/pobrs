import type { ModBrowserEntry } from "../../../backend/types";

const NO_MATCH = 0;
const SUBSTRING_RANK = 1;
const ALL_WORDS_RANK = 2;
const SPLIT_PREFIX_RANK = 3;
const SINGLE_WORD = 1;
const MIN_SPLIT_QUERY = 3;
const MIN_PART_LEN = 2;
const START = 0;
const STEP = 1;
const WORD_CHARS = /[a-z0-9]+/gu;

interface RankedMod {
  readonly entry: ModBrowserEntry;
  readonly rank: number;
}

function matchesWordPair(current: string, next: string, searchStr: string): boolean {
  for (let len1 = MIN_PART_LEN; len1 < searchStr.length; len1 += STEP) {
    if (
      current.startsWith(searchStr.slice(START, len1)) &&
      next.startsWith(searchStr.slice(len1))
    ) {
      return true;
    }
  }
  return false;
}

function matchesSplitPrefix(modLower: string, searchStr: string): boolean {
  const textWords = modLower.match(WORD_CHARS) ?? [];
  return textWords.some((current, index) => {
    const next = textWords[index + STEP];
    return next !== undefined && matchesWordPair(current, next, searchStr);
  });
}

/**
 * Scores how `modText` matches `searchStr`, porting upstream `ConfigModBrowser.lua:5-38`.
 * Returns `1` for substring match, `2` when all space-separated words appear, `3` for a single
 * word split across two consecutive words' prefixes, or `0` for no match.
 */
function fuzzyScore(modText: string, searchStr: string, words: readonly string[]): number {
  const modLower = modText.toLowerCase();
  if (modLower.includes(searchStr)) {
    return SUBSTRING_RANK;
  }
  if (words.length > SINGLE_WORD && words.every((word) => modLower.includes(word))) {
    return ALL_WORDS_RANK;
  }
  if (
    words.length === SINGLE_WORD &&
    searchStr.length >= MIN_SPLIT_QUERY &&
    matchesSplitPrefix(modLower, searchStr)
  ) {
    return SPLIT_PREFIX_RANK;
  }
  return NO_MATCH;
}

/**
 * Filters and ranks Mod Browser entries with upstream's scoring while preserving alphabetical
 * order within each rank.
 */
function filterBrowserMods(
  entries: readonly ModBrowserEntry[],
  query: string,
): readonly ModBrowserEntry[] {
  const searchStr = query.trim().toLowerCase();
  if (searchStr === "") {
    return entries;
  }
  const words = searchStr.split(/\s+/u).filter(Boolean);
  return entries
    .map((entry): RankedMod => ({ entry, rank: fuzzyScore(entry.text, searchStr, words) }))
    .filter((item: RankedMod) => item.rank > NO_MATCH)
    .toSorted((left: RankedMod, right: RankedMod) => left.rank - right.rank)
    .map((item: RankedMod) => item.entry);
}

export { filterBrowserMods, fuzzyScore };
