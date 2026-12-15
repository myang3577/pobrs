// The lines of the socket group tooltip (`SkillsTab:AddSocketGroupTooltip`).

// Sets and destructured tuples are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemCorruption, GroupGemStates, SkillEffect } from "../../../backend/types/gems";
import type { GemState, InactiveGem } from "../../../backend/types/skills/group-states";
import type { GemView, SkillGroupView } from "../../../backend/types";

/** One line of the tooltip. `gem` lines have the gem color. A `separator` has no text. */
interface GroupTooltipLine {
  readonly kind: "gem" | "header" | "note" | "separator" | "source";
  readonly text: string;
  readonly color?: string | undefined;
  /** The corruption of a PoE 2 gem, for example `C+1`, in the color of upstream `NEGATIVE`. */
  readonly corruption?: string | undefined;
}

const MIN_LEVEL = 1;
const NO_QUALITY = 0;
const NONE = 0;
// Active skill numbers are 1-based.
const FIRST_SKILL = 1;
const LAST = -1;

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

const SEPARATOR: GroupTooltipLine = { kind: "separator", text: "" };

/** The corruption mark of upstream (` C`, ` C+1`, or ` C-1`). A gem without corruption has none. */
const CORRUPTION_MARKS: Readonly<Record<GemCorruption, string | undefined>> = {
  corrupted: "C",
  level_down: "C-1",
  level_up: "C+1",
  none: undefined,
};

/** `+n` when the effective value is higher than the own value, else nothing. */
function bonus(own: number, effective: number): string {
  if (effective > own) {
    return `+${effective - own}`;
  }
  return "";
}

/** A level and a quality. */
interface Levels {
  readonly level: number;
  readonly quality: number;
}

/** `Name 20+1/20`: the own level and quality, and the bonuses of the build. */
function levelText(name: string, own: Levels, effective: Levels): string {
  const levelBonus = bonus(own.level, effective.level);
  const qualityBonus = bonus(own.quality, effective.quality);
  return `${name} ${own.level}${levelBonus}/${own.quality}${qualityBonus}`;
}

/** The line of an effect of an active skill, with the corruption of the gem that gives it. */
function effectLine(effect: SkillEffect, group: SkillGroupView): GroupTooltipLine {
  const own = { level: effect.base_level, quality: effect.base_quality };
  const text = levelText(effect.name, own, effect);
  const line: GroupTooltipLine = { color: effect.color ?? undefined, kind: "gem", text };
  if (effect.gem === null) {
    return line;
  }
  const corruption = group.gems[effect.gem]?.corruption ?? "none";
  return { ...line, corruption: CORRUPTION_MARKS[corruption] };
}

/** The line of a gem that does nothing. */
function gemLine(gem: GemView, state: GemState | undefined): GroupTooltipLine {
  const own = { level: gem.level ?? MIN_LEVEL, quality: gem.quality ?? NO_QUALITY };
  const text = levelText(gem.name_spec, own, state ?? own);
  return { color: gem.color ?? undefined, kind: "gem", text };
}

/** The gems that do nothing, with the reason of upstream. */
function inactiveLines(
  group: SkillGroupView,
  states: readonly GemState[],
  shown: ReadonlySet<number>,
): readonly GroupTooltipLine[] {
  return group.gems.flatMap((gem, index) => {
    if (shown.has(index)) {
      return [];
    }
    const reason = states[index]?.inactive ?? undefined;
    const line = gemLine(gem, states[index]);
    const text = [line.text, reason && INACTIVE_REASONS[reason]].filter(Boolean).join(" ");
    return [{ ...line, text }];
  });
}

/**
 * Each active skill with its effects and the skill of its main minion, then the gems that do
 * nothing with the reason.
 */
function skillLines(group: SkillGroupView, states: GroupGemStates): readonly GroupTooltipLine[] {
  const shown = new Set<number>();
  const skills = states.active_skills.flatMap((skill, position) => {
    const number = position + FIRST_SKILL;
    const lines: GroupTooltipLine[] = [
      SEPARATOR,
      { kind: "header", text: `Active Skill #${number}:` },
      ...skill.effects.map((effect) => effectLine(effect, group)),
    ];
    for (const effect of skill.effects) {
      if (effect.gem !== null) {
        shown.add(effect.gem);
      }
    }
    if (skill.minion !== null) {
      lines.push(
        SEPARATOR,
        { kind: "header", text: `Active Skill #${number}'s Main Minion Skill:` },
        effectLine(skill.minion, group),
      );
    }
    return lines;
  });
  const inactive = inactiveLines(group, states.gems, shown);
  const inactiveHeader: GroupTooltipLine[] = [];
  if (inactive.length > NONE) {
    inactiveHeader.push(SEPARATOR, { kind: "header", text: "Inactive Gems:" });
  }
  return [...skills, ...inactiveHeader, ...inactive];
}

/**
 * `lines` without the separators that upstream's tooltip does not draw: a separator needs a line
 * before it and a text line after it, and two separators do not follow each other.
 */
function drawnSeparators(lines: readonly GroupTooltipLine[]): readonly GroupTooltipLine[] {
  const drawn: GroupTooltipLine[] = [];
  for (const line of lines) {
    const last = drawn.at(LAST);
    if (line.kind !== "separator" || (last !== undefined && last.kind !== "separator")) {
      drawn.push(line);
    }
  }
  if (drawn.at(LAST)?.kind === "separator") {
    drawn.pop();
  }
  return drawn;
}

/** The lines of the tooltip of a group, from the states of its gems and its active skills. */
function groupTooltipLines(
  group: SkillGroupView,
  states: GroupGemStates,
): readonly GroupTooltipLine[] {
  if (states.explode_sources !== undefined && states.explode_sources.length > NONE) {
    return states.explode_sources.map((name) => ({ kind: "source", text: `Source: ${name}` }));
  }
  const lines: GroupTooltipLine[] = [];
  if (group.enabled && states.gems.some((state) => state.inactive === "weapon_set")) {
    lines.push({
      kind: "note",
      text: "Note: this group is disabled because it is socketed in the inactive weapon set.",
    });
  }
  if (group.granted_by !== null) {
    lines.push({ kind: "source", text: `Source: ${group.granted_by.name}` }, SEPARATOR);
  } else if (group.source === "Config") {
    lines.push({ kind: "source", text: "Source: Custom Modifiers" }, SEPARATOR);
  }
  return drawnSeparators([...lines, ...skillLines(group, states)]);
}

export { groupTooltipLines };
