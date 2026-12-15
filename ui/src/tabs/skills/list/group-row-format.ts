// Row text formatting of the Socket Groups list (`SkillListControl:GetRowValue`, `CalcSetup.lua`).

import type { Game, GemColor, SkillGroupView } from "../../../backend/types";

const EMPTY = 0;
const SECOND_WEAPON_SET = 2;
const FIRST_WEAPON_SLOTS = new Set(["Weapon 1", "Weapon 2"]);
const SECOND_WEAPON_SLOTS = new Set(["Weapon 1 Swap", "Weapon 2 Swap"]);

/** One colored socket letter in the PoE 1 row suffix (`R-G-B-W`). */
interface GemColorToken {
  readonly char: "B" | "G" | "R" | "W";
  readonly color: GemColor;
}

const GEM_COLOR_CHARS: Readonly<Record<GemColor, GemColorToken["char"]>> = {
  dex: "G",
  int: "B",
  none: "W",
  str: "R",
};

/** Formatted display parts of one row in the Socket Groups list. */
interface SocketGroupRowParts {
  readonly label: string;
  readonly disabled: boolean;
  readonly muted: boolean;
  readonly mainSuffix: "(Active)" | "(Forced Active)" | undefined;
  readonly fullDps: boolean;
  readonly colors: readonly GemColorToken[];
}

/**
 * Display label of a socket group (`CalcSetup.lua:1990-2001`, `SkillListControl.lua:81`).
 * Uses the user label, else enabled active skills, else `<No active skills>` (or `?` before calc).
 */
function socketGroupDisplayLabel(group: SkillGroupView, evaluated: boolean): string {
  if (group.label !== null && group.label.trim() !== "") {
    return group.label;
  }
  if (group.active_skills.length > EMPTY) {
    return group.active_skills.join(", ");
  }
  if (evaluated) {
    return "<No active skills>";
  }
  return "?";
}

/** Whether `slot` belongs to the active weapon set in PoE 1 (`CalcSetup.lua:1684`). */
function isSlotEnabled(game: Game, slot: string | null, weaponSet: number): boolean {
  if (game !== "poe1" || slot === null) {
    return true;
  }
  if (FIRST_WEAPON_SLOTS.has(slot)) {
    return weaponSet !== SECOND_WEAPON_SET;
  }
  if (SECOND_WEAPON_SLOTS.has(slot)) {
    return weaponSet === SECOND_WEAPON_SET;
  }
  return true;
}

/** Trailing enabled gem color letters for PoE 1 user groups (`SkillListControl.lua:96-114`). */
function gemColorTokens(group: SkillGroupView, game: Game): readonly GemColorToken[] {
  if (game !== "poe1" || group.source !== null) {
    return [];
  }
  const tokens: GemColorToken[] = [];
  for (const gem of group.gems) {
    if (gem.enabled && gem.color !== undefined) {
      tokens.push({ char: GEM_COLOR_CHARS[gem.color], color: gem.color });
    }
  }
  return tokens;
}

function activeSuffix(isMain: boolean, disabled: boolean): SocketGroupRowParts["mainSuffix"] {
  if (!isMain) {
    return undefined;
  }
  if (disabled) {
    return "(Forced Active)";
  }
  return "(Active)";
}

interface FormatRowInput {
  readonly group: SkillGroupView;
  readonly game: Game;
  readonly evaluated: boolean;
  readonly isMain: boolean;
  readonly weaponSet: number;
}

/** Formats one row of the Socket Groups list to match upstream `SkillListControl:GetRowValue`. */
function formatSocketGroupRow({
  group,
  game,
  evaluated,
  isMain,
  weaponSet,
}: FormatRowInput): SocketGroupRowParts {
  const label = socketGroupDisplayLabel(group, evaluated);
  const disabled = !group.enabled || !isSlotEnabled(game, group.slot, weaponSet);
  return {
    colors: gemColorTokens(group, game),
    disabled,
    fullDps: group.include_in_full_dps,
    label,
    mainSuffix: activeSuffix(isMain, disabled),
    muted: disabled && !isMain,
  };
}

export { formatSocketGroupRow, gemColorTokens, isSlotEnabled, socketGroupDisplayLabel };
