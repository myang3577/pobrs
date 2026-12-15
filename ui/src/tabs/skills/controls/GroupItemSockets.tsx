// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ItemSockets, SkillGroupView } from "../../../backend/types";
import type { JSX } from "react";

interface GroupItemSocketsProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly groupTitle: string;
  /** Rebuilds the sockets of the item of the slot. */
  readonly onOptimiseSockets: (groupIndex: number) => Promise<boolean>;
}

/** The text after `Item sockets:`. */
function socketsLine(sockets: ItemSockets): string {
  if (sockets.kind === "sockets") {
    return sockets.line;
  }
  return "This item cannot have sockets";
}

/**
 * The sockets of the item in the slot of a `PoE` 1 group (`socketsLabel`) and the Optimise Sockets
 * button right of them. Nothing shows without an item in the slot.
 */
function GroupItemSockets({
  group,
  groupIndex,
  groupTitle,
  onOptimiseSockets,
}: GroupItemSocketsProps): JSX.Element | undefined {
  const sockets = group.item_sockets;
  if (sockets === null) {
    return undefined;
  }
  return (
    <div className="skill-group-controls">
      <span className="group-item-sockets">Item sockets: {socketsLine(sockets)}</span>
      {group.optimise_sockets !== "hidden" && (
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

export { GroupItemSockets };
