// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ItemRow } from "./item-rows";
import type { JSX } from "react";

/** The copies of a compared item, and the preview of "Equip". */
interface CopyActions {
  /** Copies the compared item. `equip` also equips it in the active build. */
  readonly handleCopy: (row: ItemRow, equip: boolean) => void;
  /** Shows the stat changes of "Equip" (`hoverEquipItem` of upstream). */
  readonly handleEquipHover: (row: ItemRow, anchor: HTMLElement) => void;
  readonly handleEquipHoverEnd: () => void;
}

interface CopyButtonsProps {
  readonly row: ItemRow;
  readonly actions: CopyActions;
}

/** "Copy" and "Equip" of a compared item, or "Missing slot" when the active build lacks it. */
function CopyButtons({ row, actions }: CopyButtonsProps): JSX.Element | undefined {
  const item = row.compared;
  if (item === undefined) {
    return undefined;
  }
  function showEquip(event: { readonly currentTarget: HTMLElement }): void {
    actions.handleEquipHover(row, event.currentTarget);
  }
  return (
    <span className="compare-copy-buttons">
      <button
        type="button"
        aria-label={`Copy ${item.title} from ${row.label}`}
        onClick={() => {
          actions.handleCopy(row, false);
        }}
      >
        Copy
      </button>
      {row.slotMissing && <span className="muted">Missing slot</span>}
      {!row.slotMissing && (
        <button
          type="button"
          aria-label={`Equip ${item.title} in ${row.label}`}
          onBlur={actions.handleEquipHoverEnd}
          onClick={() => {
            actions.handleCopy(row, true);
          }}
          onFocus={showEquip}
          onMouseEnter={showEquip}
          onMouseLeave={actions.handleEquipHoverEnd}
        >
          Equip
        </button>
      )}
    </span>
  );
}

export { CopyButtons };
export type { CopyActions };
