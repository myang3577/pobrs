import type { TimelessModOption } from "../../../../backend/types";

/** `Minimum Node Weight` of a row: a number, or upstream's `required` (any positive score). */
type MinimumWeight = number | "required";

/** One row of a search list: a Legion passive and its weights. */
interface FinderFilter {
  readonly mod_id: string;
  readonly weight: number;
  readonly second_weight: number;
  readonly min_weight: MinimumWeight;
}

const REQUIRED = "required";
/** The least score of a `required` row (`desiredNode[4] = 0.001`). */
const REQUIRED_MIN_WEIGHT = 0.001;
/** The weight of a column that is not a number (`tonumber(...) or 0.001`). */
const MISSING_WEIGHT = 0.001;
/** The weight of a passive with one weight and no number (`... or 1`). */
const SINGLE_WEIGHT = 1;
const NO_WEIGHT = 0;
const NOT_FOUND = -1;
/** The first jewel type whose additions roll their stats, and the first with fixed values. */
const FIRST_ABYSS_TYPE = 7;
const FIRST_FIXED_TYPE = 2;
const DECIMAL = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/u;
const HEX = /^0[xX][\da-fA-F]+$/u;
/** Lua's `%s`. */
const TOKEN = /[^,\t\n\v\f\r ]+/gu;
/** Significant digits of Lua's `tostring` (`%.14g`). */
const LUA_DIGITS = 14;

/** Lua `tonumber` of a token, or `undefined`. */
function luaNumber(token: string | undefined): number | undefined {
  if (token === undefined || !(DECIMAL.test(token) || HEX.test(token))) {
    return undefined;
  }
  return Number(token);
}

/** Lua `tostring` of a number. */
function luaText(value: number): string {
  return String(Number(value.toPrecision(LUA_DIGITS)));
}

/** Nonempty lines of the upstream search list. */
function searchLines(text: string): readonly string[] {
  return text.split(/[\r\n]+/u).filter((line) => line !== "");
}

/** Tokens of a row, split at commas and spaces as in `parseSearchList`. */
function rowTokens(line: string): readonly string[] {
  return line.match(TOKEN) ?? [];
}

function visibleMod(
  [id, first]: readonly string[],
  mods: readonly TimelessModOption[],
): TimelessModOption | undefined {
  if (first === undefined) {
    return undefined;
  }
  return mods.find((entry) => entry.id === id);
}

/** Rows that the UI cannot edit, including an ID with no weights. */
function hiddenLines(text: string, mods: readonly TimelessModOption[]): readonly string[] {
  return searchLines(text).filter((line) => visibleMod(rowTokens(line), mods) === undefined);
}

/** Every hidden desired ID still excludes a fallback for the same passive. */
function hiddenDesiredIds(text: string, mods: readonly TimelessModOption[]): readonly string[] {
  const ids = new Set<string>();
  for (const line of hiddenLines(text, mods)) {
    const [id] = rowTokens(line);
    if (id !== undefined) {
      ids.add(id);
    }
  }
  return [...ids];
}

/**
 * Whether a row of `mod` has one weight (`singleStat`): the Legion passives with fixed values, and
 * the additions before the Abyss jewels. A total stat has two.
 */
function singleStat(mod: TimelessModOption, jewelType: number): boolean {
  if (mod.id.startsWith("total_")) {
    return false;
  }
  if (mod.is_replacement) {
    return jewelType >= FIRST_FIXED_TYPE && jewelType < FIRST_ABYSS_TYPE;
  }
  return jewelType < FIRST_ABYSS_TYPE;
}

/** The weight of a column: `required` is 0, and a token that is not a number is 0.001. */
function columnWeight(token: string | undefined): number {
  if (token === REQUIRED) {
    return NO_WEIGHT;
  }
  return luaNumber(token) ?? MISSING_WEIGHT;
}

/** The minimum weight of a row. A `required` weight column makes the row required too. */
function rowMinimum(row: readonly string[]): MinimumWeight {
  const [, first, second, minimum] = row;
  if (minimum === REQUIRED || (minimum === undefined && [first, second].includes(REQUIRED))) {
    return REQUIRED;
  }
  return luaNumber(minimum) ?? NO_WEIGHT;
}

/** The first weight of a row: one weight falls back to the second column, then 1. */
function firstWeight([first, second]: readonly (string | undefined)[], single: boolean): number {
  if (single) {
    return luaNumber(first) ?? luaNumber(second) ?? SINGLE_WEIGHT;
  }
  return columnWeight(first);
}

/** The filter of a row of `mod`, as `searchSingleSocket` reads the row. */
function rowFilter(
  row: readonly string[],
  mod: TimelessModOption,
  jewelType: number,
): FinderFilter {
  const [, first, second] = row;
  return {
    min_weight: rowMinimum(row),
    mod_id: mod.id,
    second_weight: columnWeight(second),
    weight: firstWeight([first, second], singleStat(mod, jewelType)),
  };
}

/** The least score of a minimum weight. */
function leastScore(minimum: MinimumWeight): number {
  if (minimum === REQUIRED) {
    return REQUIRED_MIN_WEIGHT;
  }
  return minimum;
}

/** Both minimum weights of a passive that two rows name: upstream checks each one. */
function strictest(first: MinimumWeight, second: MinimumWeight): MinimumWeight {
  if (leastScore(first) >= leastScore(second)) {
    return first;
  }
  return second;
}

/** `filters` with the filter of a row: a later row of the same passive sets its weights. */
function withRow(filters: readonly FinderFilter[], filter: FinderFilter): readonly FinderFilter[] {
  const index = filters.findIndex((entry) => entry.mod_id === filter.mod_id);
  if (index === NOT_FOUND) {
    return [...filters, filter];
  }
  return filters.map((entry, at) => {
    if (at !== index) {
      return entry;
    }
    return { ...filter, min_weight: strictest(entry.min_weight, filter.min_weight) };
  });
}

/**
 * The filters of a saved search list. Rows of passives that `mods` does not have, and rows without
 * a weight, are left out, as the search leaves them out.
 */
function searchListFilters(
  text: string,
  mods: readonly TimelessModOption[],
  jewelType: number,
): readonly FinderFilter[] {
  let filters: readonly FinderFilter[] = [];
  for (const line of searchLines(text)) {
    const row = rowTokens(line);
    const mod = visibleMod(row, mods);
    if (mod !== undefined) {
      filters = withRow(filters, rowFilter(row, mod, jewelType));
    }
  }
  return filters;
}

/** Weights can be signed. The minimum score must be nonnegative. */
function validFilter({ min_weight, second_weight, weight }: FinderFilter): boolean {
  const minimum = leastScore(min_weight);
  return (
    Number.isFinite(minimum) &&
    minimum >= NO_WEIGHT &&
    [weight, second_weight].every((each) => Number.isFinite(each))
  );
}

function minimumText(minimum: MinimumWeight): string {
  if (minimum === REQUIRED) {
    return REQUIRED;
  }
  return luaText(minimum);
}

/** The text of a search list: one `id, weight, second weight, minimum weight` line for each row. */
function searchListText(filters: readonly FinderFilter[], hidden: readonly string[]): string {
  const visible = filters.map(({ min_weight, mod_id, second_weight, weight }) =>
    [mod_id, luaText(weight), luaText(second_weight), minimumText(min_weight)].join(", "),
  );
  return [...visible, ...hidden].join("\n");
}

export {
  REQUIRED,
  hiddenDesiredIds,
  hiddenLines,
  leastScore,
  searchListFilters,
  searchListText,
  validFilter,
};
export type { FinderFilter, MinimumWeight };
