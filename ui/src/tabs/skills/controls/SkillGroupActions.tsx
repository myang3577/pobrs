// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

interface SkillGroupActionsProps {
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly includeInFullDps: boolean;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
  readonly onRemoveGroup: (groupIndex: number) => Promise<boolean>;
}

/** The Include in Full DPS toggle and the Delete Group button of a skill group. */
function SkillGroupActions({
  groupIndex,
  groupTitle,
  includeInFullDps,
  onSetFullDps,
  onRemoveGroup,
}: SkillGroupActionsProps): JSX.Element {
  return (
    <div className="skill-group-actions">
      <label className="check">
        <input
          type="checkbox"
          checked={includeInFullDps}
          aria-label={`Include ${groupTitle} in Full DPS`}
          onChange={(event) => {
            void onSetFullDps(groupIndex, event.target.checked);
          }}
        />
        Include in Full DPS
      </label>
      <button
        type="button"
        aria-label={`Delete skill group ${groupTitle}`}
        onClick={() => {
          void onRemoveGroup(groupIndex);
        }}
      >
        Delete Group
      </button>
    </div>
  );
}

export { SkillGroupActions };
