// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { EnchantItemDialog } from "./EnchantItemDialog";
import type { JSX } from "react";
import { useState } from "react";

const FIRST_SLOT = 0;
const SECOND_SLOT = 1;
const NONE = 0;

interface EnchantButtonsProps {
  readonly itemId: number;
  /** Number of enchantment slots on the item (`0`, `1`, or `2`). */
  readonly slotCount: number;
  /** Number of enchantment modifier lines currently on the item. */
  readonly enchantCount: number;
  readonly loaded: boolean;
  readonly disabled: boolean;
  readonly onEnchant: (itemId: number, slot: number, line: string | null) => Promise<boolean>;
}

/**
 * Upstream "Change Enchantment..." and "Change Enchantment 2..." buttons (`ItemsTab.lua:552-563`).
 */
function EnchantButtons({
  itemId,
  slotCount,
  enchantCount,
  loaded,
  disabled,
  onEnchant,
}: EnchantButtonsProps): JSX.Element | undefined {
  const [openSlot, setOpenSlot] = useState<number>();
  if (slotCount === NONE) {
    return undefined;
  }
  const showSecond = slotCount > SECOND_SLOT && enchantCount > NONE;
  return (
    <>
      <button
        type="button"
        disabled={disabled || !loaded}
        onClick={() => {
          setOpenSlot(FIRST_SLOT);
        }}
      >
        Change Enchantment...
      </button>
      {showSecond && (
        <button
          type="button"
          disabled={disabled || !loaded}
          onClick={() => {
            setOpenSlot(SECOND_SLOT);
          }}
        >
          Change Enchantment 2...
        </button>
      )}
      {openSlot !== undefined && (
        <EnchantItemDialog
          itemId={itemId}
          slot={openSlot}
          disabled={disabled}
          onApply={async (line) => onEnchant(itemId, openSlot, line)}
          onClose={() => {
            setOpenSlot(undefined);
          }}
        />
      )}
    </>
  );
}

export { EnchantButtons };
