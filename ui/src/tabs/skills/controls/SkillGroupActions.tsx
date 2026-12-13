// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The order buttons are a small local component. Indexes zero and one read clearer as literals.
/* oxlint-disable react/no-multi-comp, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ConfirmButton } from "../../../shared/confirm-button/ConfirmButton";
import { CopyButton } from "../../../header/CopyButton";
import type { JSX } from "react";
import type { SkillGroupView } from "../../../backend/types";
import { formatSkillGroup } from "./skill-group-clipboard";

/** Reorder and duplicate handlers of the skill group list. */
interface SkillGroupOrder {
  /** Number of skill groups in the active skill set. */
  readonly count: number;
  readonly onMove: (fromIndex: number, toIndex: number) => Promise<boolean>;
  readonly onDuplicate: (groupIndex: number) => Promise<boolean>;
}

interface SkillGroupActionsProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly order: SkillGroupOrder | undefined;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
  readonly onRemoveGroup: (groupIndex: number) => Promise<boolean>;
  /** Rebuilds the sockets of the item of the slot. The view hides the button for PoE 2. */
  readonly onOptimiseSockets: (groupIndex: number) => Promise<boolean>;
}

interface SkillGroupOrderButtonsProps {
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly order: SkillGroupOrder;
  readonly canCopy: boolean;
}

/** Move Up, Move Down, and Duplicate of a skill group. */
function SkillGroupOrderButtons({
  groupIndex,
  groupTitle,
  order,
  canCopy,
}: SkillGroupOrderButtonsProps): JSX.Element {
  return (
    <>
      <button
        type="button"
        aria-label={`Move skill group ${groupTitle} up`}
        disabled={groupIndex === 0}
        onClick={() => {
          void order.onMove(groupIndex, groupIndex - 1);
        }}
      >
        Move Up
      </button>
      <button
        type="button"
        aria-label={`Move skill group ${groupTitle} down`}
        disabled={groupIndex >= order.count - 1}
        onClick={() => {
          void order.onMove(groupIndex, groupIndex + 1);
        }}
      >
        Move Down
      </button>
      {canCopy && (
        <button
          type="button"
          aria-label={`Duplicate skill group ${groupTitle}`}
          onClick={() => {
            void order.onDuplicate(groupIndex);
          }}
        >
          Duplicate
        </button>
      )}
    </>
  );
}

/**
 * The Include in Full DPS toggle, the order buttons, Copy, and Delete Group of a skill group.
 * Deleting a group with gems asks first. A group that an item or a passive grants has no copy, and
 * the user cannot delete it while the build uses the source.
 */
function SkillGroupActions(props: SkillGroupActionsProps): JSX.Element {
  const { group, groupIndex, groupTitle, onSetFullDps, onRemoveGroup } = props;
  const canCopy = group.granted_by === null;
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
      {props.order !== undefined && (
        <SkillGroupOrderButtons
          groupIndex={groupIndex}
          groupTitle={groupTitle}
          order={props.order}
          canCopy={canCopy}
        />
      )}
      {canCopy && <CopyButton label={`skill group ${groupTitle}`} text={formatSkillGroup(group)} />}
      {canCopy && group.optimise_sockets !== "hidden" && (
        <button
          type="button"
          aria-label={`Optimise sockets of ${groupTitle}`}
          title="Rebuild the item's sockets to match the groups assigned to it."
          disabled={group.optimise_sockets === "disabled"}
          onClick={() => {
            void props.onOptimiseSockets(groupIndex);
          }}
        >
          Optimise Sockets
        </button>
      )}
      {group.granted_by === null && (
        <ConfirmButton
          label="Delete Group"
          ariaLabel={`Delete skill group ${groupTitle}`}
          confirmLabel="Confirm Delete?"
          confirmAriaLabel={`Confirm delete skill group ${groupTitle}`}
          needsConfirm={group.gems.length > 0}
          onConfirm={() => {
            void onRemoveGroup(groupIndex);
          }}
        />
      )}
    </div>
  );
}

export { SkillGroupActions };
export type { SkillGroupOrder };
