// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { MANAGE_LABEL } from "../../toolbar/specs/SpecSelect";
import type { SpecCompareState } from "./use-spec-compare";
import type { TreeSpecSummary } from "../../../backend/types";
import { specListText } from "../../toolbar/specs/spec-row";

/** The value of the last entry of the drop-down, which opens the spec manager. */
const MANAGE_VALUE = "manage";

interface SpecCompareControlProps {
  readonly sets: readonly TreeSpecSummary[];
  readonly state: SpecCompareState;
  /** Opens the tree spec manager from the last entry of the drop-down. */
  readonly onManageSpecs: (() => void) | undefined;
}

/**
 * The "Compare:" check box of upstream `TreeTab`, and while it is checked, the drop-down of all
 * specs to compare with the active spec.
 */
function SpecCompareControl({ sets, state, onManageSpecs }: SpecCompareControlProps): JSX.Element {
  return (
    <>
      <label>
        Compare:
        <input
          type="checkbox"
          checked={state.comparing}
          onChange={(event) => {
            state.setComparing(event.target.checked);
          }}
        />
      </label>
      {state.comparing && (
        <select
          aria-label="Compared tree"
          value={String(state.compareSpec)}
          onChange={(event) => {
            if (event.target.value === MANAGE_VALUE) {
              onManageSpecs?.();
            } else {
              state.setCompareSpec(Number(event.target.value));
            }
          }}
        >
          {sets.map((spec) => (
            <option key={spec.id} value={spec.id}>
              {specListText(spec)}
            </option>
          ))}
          {onManageSpecs !== undefined && <option value={MANAGE_VALUE}>{MANAGE_LABEL}</option>}
        </select>
      )}
    </>
  );
}

export { SpecCompareControl };
