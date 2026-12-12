// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcsInspectView, CalcsSkillTarget } from "../../../backend/types";
import { comparedCalcsEdit, useSideCalcs } from "./use-side-calcs";
import { useCallback, useState } from "react";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import { CompareCalcsSections } from "./CompareCalcsSections";
import { CompareCalcsSide } from "./CompareCalcsSide";
import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";
import { compareCalcSections } from "./calc-rows";
import { useObjectRevision } from "./use-object-revision";

const NONE = 0;

/** The Calcs comparison of upstream: a skill header for each build and their sections. */
function CompareCalcs(props: CompareViewProps): JSX.Element {
  const { compared, index, onEditCompared, primary, workbench } = props;
  const { compare } = workbench;
  const [onlyDifferences, setOnlyDifferences] = useState(true);
  const inspectCompared = useCallback(
    async (target: CalcsSkillTarget, cell?: string): Promise<CalcsInspectView> =>
      compare.inspectComparedCalcs(index, target, cell),
    [compare, index],
  );
  const primaryCalcs = useSideCalcs(primary, workbench.buildRevision, workbench.inspectCalcs);
  const comparedCalcs = useSideCalcs(compared, useObjectRevision(compared), inspectCompared);
  const sections = compareCalcSections(
    primaryCalcs.inspected.sections,
    comparedCalcs.inspected.sections,
    onlyDifferences,
  );
  async function updateCompared(input: CalcsSkillChoicesInput): Promise<boolean> {
    return onEditCompared(comparedCalcsEdit(input));
  }
  return (
    <div className="compare-calcs">
      <div className="compare-sides">
        <CompareCalcsSide
          name="Your build"
          label={props.primaryLabel}
          build={primary}
          calcs={primaryCalcs}
          onUpdate={workbench.edits.handleUpdateCalcsSkillChoices}
        />
        <CompareCalcsSide
          name="Compared build"
          label={props.comparedLabel}
          build={compared}
          calcs={comparedCalcs}
          onUpdate={updateCompared}
        />
      </div>
      <label
        className="check"
        title="Show only rows that differ between both builds. Disable to include unchanged rows."
      >
        <input
          type="checkbox"
          checked={onlyDifferences}
          onChange={(event) => {
            setOnlyDifferences(event.target.checked);
          }}
        />
        Show only differences
      </label>
      <CompareCalcsSections
        sections={sections}
        primaryLabel={props.primaryLabel}
        comparedLabel={props.comparedLabel}
      />
      {sections.length === NONE && <p className="muted">No differences.</p>}
    </div>
  );
}

export { CompareCalcs };
