// The lines of the socket group tooltip (`SkillsTab:AddSocketGroupTooltip`).

// Sets and destructured tuples are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemState, InactiveGem } from "../../../backend/types/gems";
import type { GemView, SkillGroupView } from "../../../backend/types";

/** One line of the tooltip. `gem` lines have the gem color. */
interface GroupTooltipLine {
  readonly kind: "gem" | "header" | "note" | "source";
  readonly text: string;
  readonly color?: string | undefined;
}

const MIN_LEVEL = 1;
const NO_QUALITY = 0;
const NONE = 0;
// Active skill numbers are 1-based.
const FIRST_SKILL = 1;

/** The reason text of upstream after an inactive gem. An inactive group has none. */
const INACTIVE_REASONS: Readonly<Record<InactiveGem, string>> = {
  cannot_apply: "(Cannot apply to any of the active skills)",
  disabled: "(Disabled)",
  group_disabled: "",
  superseded: "(Superseded)",
  unsupported: "(Unsupported)",
  unusable: "(Unusable)",
  weapon_set: "",
};

/** `+n` when the effective value is higher than the own value, else nothing. */
function bonus(own: number, effective: number): string {
  if (effective > own) {
    return `+${effective - own}`;
  }
  return "";
}

/** `Name 20+1/20`: the own level and quality, and the bonuses of the build. */
function gemLine(name: string, gem: GemView, state: GemState | undefined): GroupTooltipLine {
  const level = gem.level ?? MIN_LEVEL;
  const quality = gem.quality ?? NO_QUALITY;
  const levelBonus = bonus(level, state?.level ?? level);
  const qualityBonus = bonus(quality, state?.quality ?? quality);
  const text = `${name} ${level}${levelBonus}/${quality}${qualityBonus}`;
  return { color: gem.color ?? undefined, kind: "gem", text };
}

/** The gem indexes of the active skills that do something, in skill order. */
function activeSkillGems(
  group: SkillGroupView,
  states: readonly (GemState | undefined)[],
): readonly (readonly [string, number])[] {
  return group.active_skills.flatMap((name, skill) => {
    const index = group.active_skill_gems[skill];
    if (index === undefined || states[index]?.inactive !== null) {
      return [];
    }
    return [[name, index] as const];
  });
}

/** The gems that do nothing, with the reason of upstream. */
function inactiveLines(
  group: SkillGroupView,
  states: readonly (GemState | undefined)[],
  shown: ReadonlySet<number>,
): readonly GroupTooltipLine[] {
  return group.gems.flatMap((gem, index) => {
    if (shown.has(index)) {
      return [];
    }
    const reason = states[index]?.inactive ?? undefined;
    const line = gemLine(gem.name_spec, gem, states[index]);
    const text = [line.text, reason && INACTIVE_REASONS[reason]].filter(Boolean).join(" ");
    return [{ ...line, text }];
  });
}

/** Each active skill with the active supports, then the gems that do nothing with the reason. */
function skillLines(
  group: SkillGroupView,
  states: readonly (GemState | undefined)[],
): readonly GroupTooltipLine[] {
  const actives = activeSkillGems(group, states);
  const supportIndexes = group.gems
    .map((gem, index) => ({ gem, index }))
    .filter(({ gem, index }) => gem.is_support && states[index]?.inactive === null)
    .filter(() => actives.length > NONE)
    .map(({ index }) => index);
  const supports = supportIndexes.flatMap((index) => {
    const gem = group.gems[index];
    if (gem === undefined) {
      return [];
    }
    return [gemLine(gem.name_spec, gem, states[index])];
  });
  const skills = actives.flatMap(([name, index], position) => {
    const gem = group.gems[index];
    if (gem === undefined) {
      return [];
    }
    const header: GroupTooltipLine = {
      kind: "header",
      text: `Active Skill #${position + FIRST_SKILL}:`,
    };
    return [header, gemLine(name, gem, states[index]), ...supports];
  });
  const shown = new Set([...actives.map(([, index]) => index), ...supportIndexes]);
  const inactive = inactiveLines(group, states, shown);
  const inactiveHeader: GroupTooltipLine[] = [];
  if (inactive.length > NONE) {
    inactiveHeader.push({ kind: "header", text: "Inactive Gems:" });
  }
  return [...skills, ...inactiveHeader, ...inactive];
}

/** The lines of the tooltip of a group, from the states of its gems in gem order. */
function groupTooltipLines(
  group: SkillGroupView,
  states: readonly GemState[],
): readonly GroupTooltipLine[] {
  const lines: GroupTooltipLine[] = [];
  if (group.enabled && states.some((state) => state.inactive === "weapon_set")) {
    lines.push({
      kind: "note",
      text: "Note: this group is disabled because it is socketed in the inactive weapon set.",
    });
  }
  if (group.granted_by !== null) {
    lines.push({ kind: "source", text: `Source: ${group.granted_by.name}` });
  }
  return [...lines, ...skillLines(group, states)];
}

export { groupTooltipLines };
