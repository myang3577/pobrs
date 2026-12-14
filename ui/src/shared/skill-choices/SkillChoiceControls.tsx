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
  readonly onChange: (update: SkillChoicesUpdate) => Promise<boolean>;
  /** Opens a monster library. Without it, the library buttons do not show. */
  readonly onOpenLibrary?: ((library: MonsterLibrary) => void) | undefined;
  /** Compact top-bar layout: hides dropdown labels and uses `Stages:` / `Mines:` labels. */
  readonly compact?: boolean | undefined;
}

/** Text of the mine count, where 0 is not set. */
function mineText(mines: number): string {
  if (mines === 0) {
    return "";
  }
  return String(mines);
}

function countLabel(compact: boolean, full: string, short: string): string {
  if (compact) {
    return short;
  }
  return full;
}

/** The stat set, part, stages, mines, and minion of a skill, for the ones that it has. */
function SkillChoiceControls({
  choices,
  name,
  onChange,
  onOpenLibrary,
  compact = false,
}: SkillChoiceControlsProps): JSX.Element {
  const { mines, minion, parts, stages, stat_sets: statSets } = choices;
  const stagesLabel = countLabel(compact, "Stages", "Stages:");
  const minesLabel = countLabel(compact, "Active Mines", "Mines:");
  return (
    <>
      {statSets.length > 1 && (
        <HeaderSelect
          label="Stat Set"
          hideLabel={compact}
          ariaLabel={`${name} stat set`}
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
          hideLabel={compact}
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
          label={stagesLabel}
          ariaLabel={`${name} stages`}
          value={String(stages)}
          onCommit={async (value) => onChange({ stages: value })}
        />
      )}
      {mines !== null && (
        <CountField
          label={minesLabel}
          ariaLabel={`${name} active mines`}
          value={mineText(mines)}
          onCommit={async (value) => onChange({ mines: value })}
        />
      )}
      {minion !== null && (
        <MinionChoiceControls
          minion={minion}
          name={name}
          hideLabel={compact}
          onChange={onChange}
          onOpenLibrary={onOpenLibrary}
        />
      )}
    </>
  );
}

export { SkillChoiceControls };
