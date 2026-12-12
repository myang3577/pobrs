// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ItemRow } from "./item-rows";
import type { JSX } from "react";

interface CopyButtonsProps {
  readonly row: ItemRow;
  /** Copies the compared item. `equip` also equips it in the active build. */
  readonly onCopy: (row: ItemRow, equip: boolean) => void;
}

/** "Copy" and "Equip" of a compared item, or "Missing slot" when the active build lacks it. */
function CopyButtons({ row, onCopy }: CopyButtonsProps): JSX.Element | undefined {
  const item = row.compared;
  if (item === undefined) {
    return undefined;
  }
  return (
    <span className="compare-copy-buttons">
      <button
        type="button"
        aria-label={`Copy ${item.title} from ${row.label}`}
        onClick={() => {
          onCopy(row, false);
        }}
      >
        Copy
      </button>
      {row.slotMissing && <span className="muted">Missing slot</span>}
      {!row.slotMissing && (
        <button
          type="button"
          aria-label={`Equip ${item.title} in ${row.label}`}
          onClick={() => {
            onCopy(row, true);
          }}
        >
          Equip
        </button>
      )}
    </span>
  );
}

export { CopyButtons };
