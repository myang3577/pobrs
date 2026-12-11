// Inline handlers are idiomatic React; minimum spec count reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props and DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { NamedSetSummary } from "../../../backend/types";
import type { SpecCompareState } from "./use-spec-compare";
import { WeaponSetCompareSummary } from "./WeaponSetCompareSummary";

interface SpecCompareControlProps {
  readonly activeSpec: number;
  readonly sets: readonly NamedSetSummary[];
  readonly state: SpecCompareState;
}

function selectValueOf(targetSpec: number | undefined): string {
  if (targetSpec === undefined) {
    return "";
  }
  return String(targetSpec);
}

/** Compact spec compare selector and `+N / -M nodes` legend for `TreeTab`. */
function SpecCompareControl({
  activeSpec,
  sets,
  state,
}: SpecCompareControlProps): JSX.Element | undefined {
  if (sets.length < 2) {
    return undefined;
  }
  const candidates = sets.filter((spec) => spec.id !== activeSpec);
  return (
    <div className="tree-compare-bar">
      <label className="set-selector">
        Compare spec
        <select
          aria-label="Compare spec"
          value={selectValueOf(state.targetSpec)}
          onChange={(event) => {
            const raw = event.target.value;
            if (raw === "") {
              state.setTargetSpec(undefined);
            } else {
              state.setTargetSpec(Number(raw));
            }
          }}
        >
          <option value="">None</option>
          {candidates.map((spec) => (
            <option key={spec.id} value={spec.id}>
              {spec.title}
            </option>
          ))}
        </select>
      </label>
      {state.loading && (
        <span className="muted" role="status">
          Comparing...
        </span>
      )}
      {state.error !== "" && (
        <span className="error" role="alert">
          {state.error}
        </span>
      )}
      {state.diff !== undefined && (
        <span className="tree-compare-legend" aria-label="Spec compare summary">
          <span className="compare-added">+{state.diff.added_nodes.length}</span>
          {" / "}
          <span className="compare-removed">-{state.diff.removed_nodes.length}</span>
          {" nodes"}
          {state.diff.changed_overrides.length > 0 &&
            `, ${state.diff.changed_overrides.length} changed`}
          {state.offGraphAdded > 0 && ` (${state.offGraphAdded} not on active tree)`}
        </span>
      )}
      {state.diff !== undefined && <WeaponSetCompareSummary diff={state.diff} />}
    </div>
  );
}

export { SpecCompareControl };
