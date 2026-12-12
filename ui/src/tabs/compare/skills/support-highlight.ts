// The gems that a hovered gem supports or that support it, as upstream `CompareTab:DrawSkills`
// Highlights them with `checkSupporting`.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemView, GroupGemStates } from "../../../backend/types";
import type { GemEntry } from "./group-matching";

const ONE = 1;

/** The support gem indexes of each active gem index of the group. */
function supportsByActive(states: GroupGemStates): ReadonlyMap<number, ReadonlySet<number>> {
  const byActive = new Map<number, Set<number>>();
  for (const skill of states.active_skills) {
    const [active, ...rest] = skill.effects;
    if (active?.gem !== null && active?.gem !== undefined) {
      const own = byActive.get(active.gem) ?? new Set<number>();
      for (const effect of rest) {
        if (effect.gem !== null) {
          own.add(effect.gem);
        }
      }
      byActive.set(active.gem, own);
    }
  }
  return byActive;
}

/** The aligned entries of a group, and the gems of the group in order, as the states count them. */
interface GroupGems {
  readonly entries: readonly GemEntry[];
  readonly groupGems: readonly GemView[];
}

/** Whether an entry is the imbued support of the group, which supports each active gem. */
function isImbued(entry: GemEntry): boolean {
  return entry.status !== "missing" && entry.gem === undefined;
}

function isActive(entry: GemEntry): boolean {
  return entry.gem !== undefined && !entry.gem.is_support;
}

/** Whether `support` supports `active` (`checkSupporting`). */
function supports(
  groupGems: readonly GemView[],
  byActive: ReadonlyMap<number, ReadonlySet<number>>,
  [support, active]: readonly [GemEntry, GemEntry],
): boolean {
  if (isImbued(support)) {
    return isActive(active);
  }
  if (support.gem === undefined || active.gem === undefined) {
    return false;
  }
  const supportIndex = groupGems.indexOf(support.gem);
  return byActive.get(groupGems.indexOf(active.gem))?.has(supportIndex) === true;
}

/**
 * The entries to highlight when the user hovers `hovered`: it and the gems of its group that it
 * supports or that support it. None when no other gem is in the relation.
 */
function supportHighlight(
  { entries, groupGems }: GroupGems,
  states: GroupGemStates,
  hovered: GemEntry,
): ReadonlySet<GemEntry> {
  const byActive = supportsByActive(states);
  const related = entries.filter(
    (entry) =>
      entry !== hovered &&
      entry.status !== "missing" &&
      (supports(groupGems, byActive, [hovered, entry]) ||
        supports(groupGems, byActive, [entry, hovered])),
  );
  if (related.length < ONE) {
    return new Set();
  }
  return new Set([hovered, ...related]);
}

export { supportHighlight };
