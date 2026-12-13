// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView } from "../../../backend/types";
import { CalcsOptions } from "../../calcs/sections/CalcsOptions";
import { CalcsSkillBar } from "../../calcs/inspect/CalcsSkillBar";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import type { JSX } from "react";
import type { SideCalcs } from "./use-side-calcs";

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

/** The skill, its choices, and the calculation mode of one build (`DrawCalcsSkillHeader`). */
function CompareCalcsSide({
  name,
  label,
  build,
  calcs,
  onUpdate,
}: CompareCalcsSideProps): JSX.Element {
  const { inspected, options, setOptions } = calcs;
  return (
    <section aria-label={name} className="compare-side">
      <h3>{label}</h3>
      <CalcsSkillBar
        skills={build.skills}
        target={inspected.target}
        choices={inspected.build?.skill_choices}
        status={inspected.status}
        error={inspected.error}
        onChange={(target) => {
          inspected.setTarget(target);
        }}
        onUpdate={onUpdate}
      >
        <CalcsOptions values={options} hasMinion={inspected.hasMinion} onChange={setOptions} />
      </CalcsSkillBar>
    </section>
  );
}

export { CompareCalcsSide };
