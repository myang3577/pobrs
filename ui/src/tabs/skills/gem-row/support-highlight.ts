// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemView, GroupGemStates } from "../../../backend/types";

const NONE: ReadonlySet<number> = new Set();

/**
 * The indexes of the support gems that apply to each active gem of a group, from the effects of
 * its active skills (upstream `supportEffect.isSupporting`).
 */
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

/** Whether the game data has the gem, as upstream checks `gemData`. */
function isKnown(gem: GemView | undefined): gem is GemView {
  return gem !== undefined && gem.enabled && gem.err_msg === null;
}

/** Whether the support gem at the first index supports the active gem at the second. */
function supports(
  gems: readonly GemView[],
  byActive: ReadonlyMap<number, ReadonlySet<number>>,
  [support, active]: readonly [number, number],
): boolean {
  return (
    gems[support]?.is_support === true &&
    gems[active]?.is_support === false &&
    byActive.get(active)?.has(support) === true
  );
}

/**
 * The gems of the group to highlight while the user hovers the gem at `hovered`: the enabled gems
 * that it supports or that support it (`GemSelectControl:CheckSupporting`). The hovered gem is not
 * in the set.
 */
function supportHighlight(
  gems: readonly GemView[],
  states: GroupGemStates | undefined,
  hovered: number | undefined,
): ReadonlySet<number> {
  if (states === undefined || hovered === undefined || !isKnown(gems[hovered])) {
    return NONE;
  }
  const byActive = supportsByActive(states);
  const related = gems.flatMap((gem, index) => {
    if (index === hovered || !isKnown(gem)) {
      return [];
    }
    const linked =
      supports(gems, byActive, [index, hovered]) || supports(gems, byActive, [hovered, index]);
    if (!linked) {
      return [];
    }
    return [index];
  });
  return new Set(related);
}

export { supportHighlight, supportsByActive };
