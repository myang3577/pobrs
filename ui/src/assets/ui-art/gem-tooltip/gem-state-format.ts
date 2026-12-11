// Text lines of the level, the quality, and the inactive reason of a gem.

// Zero is "none", which reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

import type { GemBonusSource, GemTooltip, InactiveGem } from "../../../backend/types/gems";

const BONUS_LABELS: Readonly<Record<GemBonusSource, string>> = {
  corruption: "Corruption",
  modifiers: "Modifiers",
  socket: "Socket Colour",
  supports: "Supports",
};

const INACTIVE_LABELS: Readonly<Record<InactiveGem, string>> = {
  cannot_apply: "Cannot apply to any of the active skills",
  disabled: "Disabled",
  group_disabled: "The skill group is disabled",
  superseded: "Superseded by another support gem",
  unsupported: "Unsupported",
  unusable: "The equipped items cannot use the skill",
  weapon_set: "The skill group is in the inactive weapon set",
};

/** Why the gem of the tooltip does nothing, or `undefined`. */
function inactiveReason({ state }: GemTooltip): string | undefined {
  const reason = state?.inactive ?? undefined;
  return reason && INACTIVE_LABELS[reason];
}

function signed(amount: number): string {
  if (amount < 0) {
    return String(amount);
  }
  return `+${amount}`;
}

/** The level of the gem, and the bonuses that change it. */
function levelLines({ level, max_level: maxLevel, state }: GemTooltip): readonly string[] {
  const bonuses = state?.level_bonuses ?? [];
  if (state === null || bonuses.length === 0) {
    return [`Level: ${level} / ${maxLevel}`];
  }
  const total = bonuses.reduce((sum, { amount }) => sum + amount, level);
  const limited = [`Limited to Level ${state.level}`].filter(() => total !== state.level);
  return [
    `Level: ${state.level}`,
    `${level} / ${maxLevel} Levels from Gem`,
    ...bonuses.map(({ amount, source }) => `${signed(amount)} Levels from ${BONUS_LABELS[source]}`),
    ...limited,
  ];
}

/** The quality of the gem, and the bonuses that change it. */
function qualityLines({ quality, state }: GemTooltip): readonly string[] {
  const own = [`Quality: +${quality}%`].filter(() => quality > 0);
  const bonuses = state?.quality_bonuses ?? [];
  return [
    ...own,
    ...bonuses.map(
      ({ amount, source }) => `${signed(amount)}% Quality from ${BONUS_LABELS[source]}`,
    ),
  ];
}

export { inactiveReason, levelLines, qualityLines };
