// Inline handlers are idiomatic React; memoizing each button adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { CalcMode } from "../../../backend/types";
import type { CalcsOptionValues } from "./calcs-options";
import type { CellSelection } from "./CalcSectionCard";
import type { JSX } from "react";

interface EffectListsProps {
  /** Text outputs of the calculation. */
  readonly strings: Readonly<Record<string, string>>;
  readonly options: CalcsOptionValues;
  /** Whether the skill has a minion to show. */
  readonly hasMinion: boolean;
  /** The open breakdown. A list with modifiers opens its own. */
  readonly selection: CellSelection;
}

/** A list of the Calcs tab, and the modes that show it (`CalcsTab.lua`). */
interface EffectList {
  readonly label: string;
  readonly output: string;
  readonly modes: readonly CalcMode[];
  /** Id of the breakdown of the modifiers of the list. */
  readonly breakdown?: string;
}

const LISTS: readonly EffectList[] = [
  {
    breakdown: "SkillBuffs",
    label: "Aura and Buff Skills",
    modes: ["buffed", "combat", "effective"],
    output: "BuffList",
  },
  { label: "Combat Buffs", modes: ["combat", "effective"], output: "CombatList" },
  {
    breakdown: "SkillDebuffs",
    label: "Curses and Debuffs",
    modes: ["effective"],
    output: "CurseList",
  },
];

const MINION_PREFIX = "Minion.";

/** The prefix of the outputs of the actor that the tab shows. */
function actorPrefix(options: CalcsOptionValues, hasMinion: boolean): string {
  if (options.showMinion && hasMinion) {
    return MINION_PREFIX;
  }
  return "";
}

/** The text of a list, which opens the breakdown of its modifiers when it has one. */
function listText(list: EffectList, text: string, selection: CellSelection): JSX.Element | string {
  const { breakdown } = list;
  if (breakdown === undefined || text === "") {
    return text;
  }
  return (
    <button
      type="button"
      className="stat-select-btn"
      aria-label={`${list.label}: ${text}`}
      aria-pressed={selection.selectedCell === breakdown}
      onClick={() => {
        selection.onSelectCell(breakdown);
      }}
    >
      {text}
    </button>
  );
}

/** The buffs, combat effects, and curses of the actor that the Calcs tab shows. */
function EffectLists({ strings, options, hasMinion, selection }: EffectListsProps): JSX.Element {
  const prefix = actorPrefix(options, hasMinion);
  const shown = LISTS.filter(({ modes }) => modes.includes(options.mode));
  return (
    <dl className="calcs-effect-lists" aria-label="Effects">
      {shown.map((list) => (
        <div key={list.output}>
          <dt>{list.label}:</dt>
          <dd>{listText(list, strings[`${prefix}${list.output}`] ?? "", selection)}</dd>
        </div>
      ))}
    </dl>
  );
}

export { EffectLists };
