// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, Game, SkillChoices, SkillChoicesUpdate } from "../../../../backend/types";
import { CALC_MODE_OPTIONS, calcModeOf } from "../../../calcs/sections/calcs-options";
import type { CalcsSkillChoicesInput } from "../../../../backend/types/calcs";
import type { JSX } from "react";
import { MinionDetailRows } from "../../../calcs/inspect/MinionDetailRows";
import { SelectRow } from "../../../calcs/inspect/IndexedSelectRow";
import type { SideCalcs } from "./use-side-calcs";
import type { SkillSelectLabels } from "../../../calcs/inspect/skill-select-labels";
import { SkillSelectRows } from "../../../calcs/inspect/SkillSelectRows";

interface CompareCalcsSideProps {
  /** Accessible name of the side, for example `Compared build`. */
  readonly name: string;
  /** Name of the build. */
  readonly label: string;
  readonly build: BuildView;
  readonly calcs: SideCalcs;
  /** Changes the choices of the Calcs view about a skill of the build. */
  readonly onUpdate: (input: CalcsSkillChoicesInput) => Promise<boolean>;
}

/** The labels of upstream `DrawCalcsSkillHeader`. PoE 2 has no mines row there. */
const COMPARE_LABELS: Readonly<Record<Game, SkillSelectLabels>> = {
  poe1: { mines: "Mines", socketGroup: "Socket Group", stages: "Stages" },
  poe2: { mines: undefined, socketGroup: "Socket Group", stages: "Stages" },
};
const FIRST_GROUP = 0;
/** The Compare tab has no Calcs search. */
const NO_SEARCH = "";

/** The minion choices of the selected group. `undefined` without a group. */
function minionOf(
  build: BuildView,
  groupIndex: number,
  choices: SkillChoices | null | undefined,
): SkillChoices["minion"] | undefined {
  if (build.skills[groupIndex] === undefined) {
    return undefined;
  }
  return choices?.minion;
}

/**
 * The skill, its choices, and the calculation mode of one build, in the rows and the order of
 * upstream `DrawCalcsSkillHeader`: Socket Group, Active Skill, Stat Set, Skill Part, Stages, Mines,
 * Show Minion Stats, Minion, Minion Skill, Minion Skill Stat Set, and Calc Mode.
 */
function CompareCalcsSide({
  name,
  label,
  build,
  calcs,
  onUpdate,
}: CompareCalcsSideProps): JSX.Element {
  const { inspected, options, revision, setOptions } = calcs;
  const groupIndex = inspected.target?.group_index ?? FIRST_GROUP;
  const choices = inspected.build?.skill_choices;
  async function updateChoice(choice: SkillChoicesUpdate): Promise<boolean> {
    return onUpdate({ choices: choice, groupIndex });
  }
  return (
    <section aria-label={name} className="compare-side">
      <h3>{label}</h3>
      <table className="calc-table compare-calcs-skill">
        <tbody>
          <SkillSelectRows
            labels={COMPARE_LABELS[build.game]}
            build={build}
            buildRevision={revision}
            groupIndex={groupIndex}
            choices={choices}
            search={NO_SEARCH}
            onSelectGroup={(target) => {
              inspected.setTarget(target);
            }}
            onUpdateChoices={onUpdate}
            onChoiceUpdate={updateChoice}
          />
          <MinionDetailRows
            game={build.game}
            hasMinion={inspected.hasMinion}
            showMinion={options.showMinion}
            minion={minionOf(build, groupIndex, choices)}
            search={NO_SEARCH}
            onShowMinionChange={(showMinion) => {
              setOptions({ ...options, showMinion });
            }}
            onChangeChoice={updateChoice}
          />
          <SelectRow
            label="Calc Mode"
            className="calcs-select calcs-select-mode"
            options={CALC_MODE_OPTIONS}
            value={options.mode}
            disabled={false}
            search={NO_SEARCH}
            onChange={(value) => {
              const mode = calcModeOf(value);
              if (mode !== undefined) {
                setOptions({ ...options, mode });
              }
            }}
          />
        </tbody>
      </table>
      {inspected.status === "error" && (
        <p className="error" role="alert">
          {inspected.error ?? "Failed to calculate the skill."}
        </p>
      )}
    </section>
  );
}

export { CompareCalcsSide };
