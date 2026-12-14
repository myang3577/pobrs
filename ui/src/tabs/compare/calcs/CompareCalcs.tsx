// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import { CellBreakdownPanel } from "../../calcs/sections/breakdown/CellBreakdownPanel";
import { CompareCalcsSections } from "./CompareCalcsSections";
import { CompareCalcsSide } from "./header/CompareCalcsSide";
import { CompareCellBreakdown } from "./breakdown/CompareCellBreakdown";
import { CompareEffectLines } from "./header/CompareEffectLines";
import type { CompareViewProps } from "../compare-view-props";
import type { EffectHover } from "./header/CompareEffectLines";
import type { JSX } from "react";
import type { SideCalcs } from "./header/use-side-calcs";
import { comparedCalcsEdit } from "./header/use-side-calcs";
import { useCompareCalcs } from "./use-compare-calcs";

const NONE = 0;

/** The calculation of the build whose effect line the user hovers. */
function sideOf(
  effect: EffectHover | undefined,
  [primary, compared]: readonly [SideCalcs, SideCalcs],
): SideCalcs {
  if (effect?.side === "compared") {
    return compared;
  }
  return primary;
}
const NO_STRINGS: Readonly<Record<string, string>> = {};

/**
 * The Calcs comparison of upstream: a skill header for each build, the buffs and curses of both,
 * and their sections.
 */
function CompareCalcs(props: CompareViewProps): JSX.Element {
  const { compared, onEditCompared, primary, workbench } = props;
  const state = useCompareCalcs(props);
  const { comparedCalcs, effect, onlyDifferences, primaryCalcs, sections, shown } = state;
  async function updateCompared(input: CalcsSkillChoicesInput): Promise<boolean> {
    return onEditCompared(comparedCalcsEdit(input));
  }
  const effectSide = sideOf(effect, [primaryCalcs, comparedCalcs]);
  const effectBreakdown = effectSide.inspected.cellBreakdown;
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
      <CompareEffectLines
        primary={primaryCalcs.inspected.build?.strings ?? NO_STRINGS}
        compared={comparedCalcs.inspected.build?.strings ?? NO_STRINGS}
        onHover={state.handleEffectHover}
        onHoverEnd={state.handleEffectHoverEnd}
      />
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
        pinned={state.pinned}
        onHover={state.handleHover}
        onHoverEnd={state.handleHoverEnd}
        onPin={state.handlePin}
      />
      {sections.length === NONE && onlyDifferences && state.loaded && (
        <p className="muted">No differences.</p>
      )}
      {shown?.cellId !== undefined && (
        <CompareCellBreakdown
          label={shown.label}
          primaryLabel={props.primaryLabel}
          comparedLabel={props.comparedLabel}
          primary={primaryCalcs.inspected.cellBreakdown}
          compared={comparedCalcs.inspected.cellBreakdown}
        />
      )}
      {shown === undefined && effect !== undefined && effectBreakdown !== undefined && (
        <CellBreakdownPanel
          breakdown={effectBreakdown}
          anchorRect={effect.anchor.getBoundingClientRect()}
          anchorElement={effect.anchor}
          pinned={false}
          build={effectSide.inspected.build}
          onDismiss={state.handleEffectHoverEnd}
        />
      )}
    </div>
  );
}

export { CompareCalcs };
