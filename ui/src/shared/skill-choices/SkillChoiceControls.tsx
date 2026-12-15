// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// One option is no choice, and 0 is no mines, which read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  MonsterLibrary,
  SkillChoices,
  SkillChoicesUpdate,
} from "../../backend/types/skill-choices";
import { CountField } from "./CountField";
import { HeaderSelect } from "../../header/HeaderSelect";
import type { JSX } from "react";
import { MinionChoiceControls } from "./MinionChoiceControls";
import { numberedOptions } from "./numbered-options";

interface SkillChoiceControlsProps {
  readonly choices: SkillChoices;
  /** Start of the accessible names, for example `Main skill`. */
  readonly name: string;
  /** Whether the lists show their labels. Upstream's sidebar shows the lists without labels. */
  readonly showLabels: boolean;
  readonly onChange: (update: SkillChoicesUpdate) => Promise<boolean>;
  /** Opens a monster library. Without it, the library buttons do not show. */
  readonly onOpenLibrary?: ((library: MonsterLibrary) => void) | undefined;
  /** The Compare tab bar, which labels the mine count `Mines:` as upstream `CompareTab` does. */
  readonly compact?: boolean | undefined;
}

/** The label of the mine count: `Mines:` on the Compare tab bar, else `Active Mines:`. */
function mineLabel(compact: boolean): string {
  if (compact) {
    return "Mines:";
  }
  return "Active Mines:";
}

/** Text of the mine count, where 0 is not set. */
function mineText(mines: number): string {
  if (mines === 0) {
    return "";
  }
  return String(mines);
}

/**
 * The stat set, part, stages, mines, and minion of a skill, for the ones that it has, in the order
 * of upstream `Build.lua`. A list of one stat set shows disabled.
 */
function SkillChoiceControls({
  choices,
  name,
  showLabels,
  onChange,
  onOpenLibrary,
  compact = false,
}: SkillChoiceControlsProps): JSX.Element {
  const { mines, minion, parts, stages, stat_sets: statSets } = choices;
  return (
    <>
      {statSets.length > 0 && (
        <HeaderSelect
          label="Stat Set"
          hideLabel={!showLabels}
          ariaLabel={`${name} stat set`}
          disabled={statSets.length <= 1}
          value={String(choices.stat_set)}
          options={numberedOptions(statSets)}
          onChange={(value) => {
            void onChange({ stat_set: Number(value) });
          }}
        />
      )}
      {parts.length > 1 && (
        <HeaderSelect
          label="Part"
          hideLabel={!showLabels}
          ariaLabel={`${name} part`}
          value={String(choices.part)}
          options={numberedOptions(parts)}
          onChange={(value) => {
            void onChange({ skill_part: Number(value) });
          }}
        />
      )}
      {stages !== null && (
        <CountField
          label="Stages:"
          ariaLabel={`${name} stages`}
          value={String(stages)}
          onCommit={async (value) => onChange({ stages: value })}
        />
      )}
      {mines !== null && (
        <CountField
          label={mineLabel(compact)}
          ariaLabel={`${name} active mines`}
          value={mineText(mines)}
          onCommit={async (value) => onChange({ mines: value })}
        />
      )}
      {minion !== null && (
        <MinionChoiceControls
          minion={minion}
          name={name}
          showLabels={showLabels}
          onChange={onChange}
          onOpenLibrary={onOpenLibrary}
        />
      )}
    </>
  );
}

export { SkillChoiceControls };
