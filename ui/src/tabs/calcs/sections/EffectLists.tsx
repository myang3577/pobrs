import type { CalcMode } from "../../../backend/types";
import type { CalcsOptionValues } from "./calcs-options";
import type { JSX } from "react";

interface EffectListsProps {
  /** Text outputs of the calculation. */
  readonly strings: Readonly<Record<string, string>>;
  readonly options: CalcsOptionValues;
  /** Whether the skill has a minion to show. */
  readonly hasMinion: boolean;
}

/** A list of the Calcs tab, and the modes that show it (`CalcsTab.lua`). */
interface EffectList {
  readonly label: string;
  readonly output: string;
  readonly modes: readonly CalcMode[];
}

const LISTS: readonly EffectList[] = [
  { label: "Aura and Buff Skills", modes: ["buffed", "combat", "effective"], output: "BuffList" },
  { label: "Combat Buffs", modes: ["combat", "effective"], output: "CombatList" },
  { label: "Curses and Debuffs", modes: ["effective"], output: "CurseList" },
];

const MINION_PREFIX = "Minion.";

/** The prefix of the outputs of the actor that the tab shows. */
function actorPrefix(options: CalcsOptionValues, hasMinion: boolean): string {
  if (options.showMinion && hasMinion) {
    return MINION_PREFIX;
  }
  return "";
}

/** The buffs, combat effects, and curses of the actor that the Calcs tab shows. */
function EffectLists({ strings, options, hasMinion }: EffectListsProps): JSX.Element {
  const prefix = actorPrefix(options, hasMinion);
  const shown = LISTS.filter(({ modes }) => modes.includes(options.mode));
  return (
    <dl className="calcs-effect-lists" aria-label="Effects">
      {shown.map(({ label, output }) => (
        <div key={output}>
          <dt>{label}:</dt>
          <dd>{strings[`${prefix}${output}`] ?? ""}</dd>
        </div>
      ))}
    </dl>
  );
}

export { EffectLists };
