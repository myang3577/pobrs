// Zero is no weight, and short ternaries pick the lines of a tooltip.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import type {
  TimelessModOption,
  TimelessSeedMatch,
  TimelessSeedSearchRequest,
} from "../../../../backend/types";
import { luaText } from "../saved/search-list";

/** The rows of the list show the weights of the first seven passives (`desiredIdx < 8`). */
const SHOWN_COLUMNS = 7;
const COLUMN_DIGITS = 2;
const INDENT = "        ";

/**
 * The passives of the search in upstream's `desiredIdx` order: the desired rows, then the
 * fallback rows of the other passives.
 */
function searchOrder(request: TimelessSeedSearchRequest): readonly string[] {
  const ids = request.filters.map((filter) => filter.mod_id);
  const fallback = request.fallback_filters
    .map((filter) => filter.mod_id)
    .filter((id) => !ids.includes(id) && !request.unweighted_desired_ids.includes(id));
  return [...ids, ...fallback];
}

/** The weight of each passive of a seed. */
function weightsOf(match: TimelessSeedMatch): ReadonlyMap<string, number> {
  const weights = new Map<string, number>();
  for (const node of match.matches) {
    weights.set(node.mod_id, (weights.get(node.mod_id) ?? 0) + node.weight);
  }
  return weights;
}

function columnText(weight: number): string {
  return String(Number(weight.toFixed(COLUMN_DIGITS)));
}

/** The label of a row: the seed, then the weight of each of the first passives of the search. */
function resultLabel(match: TimelessSeedMatch, order: readonly string[]): string {
  const weights = weightsOf(match);
  const columns = order.slice(0, SHOWN_COLUMNS).map((id) => columnText(weights.get(id) ?? 0));
  if (order.length > SHOWN_COLUMNS) {
    columns.push("...");
  }
  return [`${match.seed}:`, ...columns].join("  ");
}

/** The name of a passive in the tooltip: its stats joined with ` + `. */
function displayName(id: string, mods: readonly TimelessModOption[]): string {
  const mod = mods.find((entry) => entry.id === id);
  if (mod === undefined || mod.stat_lines.length === 0) {
    return mod?.name ?? id;
  }
  return mod.stat_lines.join(" + ");
}

/** The `Node List:` lines of the tooltip: each passive of the seed and the tree passives. */
function nodeListLines(
  match: TimelessSeedMatch,
  order: readonly string[],
  mods: readonly TimelessModOption[],
): readonly string[] {
  const lines = order.flatMap((id) => {
    const names = match.matches
      .filter((node) => node.mod_id === id)
      .map((node) => node.original_name);
    if (names.length === 0) {
      return [];
    }
    return [
      `${INDENT}${displayName(id, mods)}:`,
      ...names.map((name) => `${INDENT}${INDENT}${name}`),
    ];
  });
  return lines.length === 0 ? [] : ["Node List:", ...lines];
}

/** Upstream's tooltip of a row (`TimelessJewelListControl:AddValueTooltip`). */
function resultTooltip(
  match: TimelessSeedMatch,
  context: {
    readonly order: readonly string[];
    readonly mods: readonly TimelessModOption[];
    /** The line about the socket, or the line of a seed that the build has. */
    readonly heading: readonly string[];
  },
): string {
  const total =
    match.total_score > 0 ? [`Combined Node Weight: ${luaText(match.total_score)}`] : [];
  return [...context.heading, ...nodeListLines(match, context.order, context.mods), ...total].join(
    "\n",
  );
}

export { resultLabel, resultTooltip, searchOrder };
