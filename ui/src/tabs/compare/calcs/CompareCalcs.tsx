// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import { CompareCalcsSections } from "./CompareCalcsSections";
import { CompareCalcsSide } from "./CompareCalcsSide";
import { CompareCellBreakdown } from "./CompareCellBreakdown";
import type { CompareViewProps } from "../compare-view-props";
import type { JSX } from "react";
import { comparedCalcsEdit } from "./use-side-calcs";
import { useCompareCalcs } from "./use-compare-calcs";

const NONE = 0;

/** The Calcs comparison of upstream: a skill header for each build and their sections. */
function CompareCalcs(props: CompareViewProps): JSX.Element {
  const { compared, onEditCompared, primary, workbench } = props;
  const state = useCompareCalcs(props);
  const { comparedCalcs, hovered, onlyDifferences, primaryCalcs, sections } = state;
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
            state.setOnlyDifferences(event.target.checked);
          }}
        />
        Show only differences
      </label>
      {state.differencesError !== undefined && (
        <p className="banner error">{state.differencesError}</p>
      )}
      <CompareCalcsSections
        sections={sections}
        primaryLabel={props.primaryLabel}
        comparedLabel={props.comparedLabel}
        onHover={state.handleHover}
        onHoverEnd={state.handleHoverEnd}
      />
      {sections.length === NONE && <p className="muted">No differences.</p>}
      {hovered?.cellId !== undefined && (
        <CompareCellBreakdown
          label={hovered.label}
          primaryLabel={props.primaryLabel}
          comparedLabel={props.comparedLabel}
          primary={primaryCalcs.inspected.cellBreakdown}
          compared={comparedCalcs.inspected.cellBreakdown}
        />
      )}
    </div>
  );
}

export { CompareCalcs };
