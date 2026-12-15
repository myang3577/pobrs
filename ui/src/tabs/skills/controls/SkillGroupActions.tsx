// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { SkillGroupView } from "../../../backend/types";

interface SkillGroupActionsProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
  /** Rebuilds the sockets of the item of the slot. The view hides the button for PoE 2. */
  readonly onOptimiseSockets: (groupIndex: number) => Promise<boolean>;
}

/** The Include in Full DPS toggle and Optimise Sockets action of the selected skill group. */
function SkillGroupActions({
  group,
  groupIndex,
  groupTitle,
  onSetFullDps,
  onOptimiseSockets,
}: SkillGroupActionsProps): JSX.Element {
  return (
    <div className="skill-group-actions">
      <label className="check">
        <input
          type="checkbox"
          checked={group.include_in_full_dps}
          aria-label={`Include ${groupTitle} in Full DPS`}
          onChange={(event) => {
            void onSetFullDps(groupIndex, event.target.checked);
          }}
        />
        Include in Full DPS
      </label>
      {group.granted_by === null && group.optimise_sockets !== "hidden" && (
        <button
          type="button"
          aria-label={`Optimise sockets of ${groupTitle}`}
          title="Rebuild the item's sockets to match the groups assigned to it."
          disabled={group.optimise_sockets === "disabled"}
          onClick={() => {
            void onOptimiseSockets(groupIndex);
          }}
        >
          Optimise Sockets
        </button>
      )}
    </div>
  );
}

export { SkillGroupActions };
