// Inline handlers are idiomatic React; anoint numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly tree notable arrays.

import type { Game, TreeGraphView } from "../../../../../backend/types";
import { useMemo, useState } from "react";
import { AnointDialog } from "./AnointDialog";
import type { AnointRanking } from "./anoint-rank-settings";
import type { JSX } from "react";
import { treeNotablesOf } from "./tree-notables";

const FIRST_ANOINT = 0;

interface AnointButtonsProps {
  readonly game: Game;
  /** Notables that the anoints of the item allocate. */
  readonly anoints: readonly string[];
  /** Number of anoints that the item can have. */
  readonly slotCount: number;
  readonly tree: TreeGraphView | undefined;
  readonly buildRevision: number;
  readonly anointRanking: AnointRanking | undefined;
  readonly disabled: boolean;
  readonly onApply: (slot: number, notable: string | null) => Promise<boolean>;
}

/** The label of the button of the zero-based anoint `slot`: "Anoint...", "Anoint 2...", and on. */
function buttonLabel(slot: number): string {
  if (slot === FIRST_ANOINT) {
    return "Anoint...";
  }
  return `Anoint ${slot + 1}...`;
}

/**
 * The "Anoint..." buttons of upstream `ItemsTab`. The button of a later anoint shows when the item
 * has the anoints before it. Each opens the "Anoint Item" dialog.
 */
function AnointButtons({
  game,
  anoints,
  slotCount,
  tree,
  buildRevision,
  anointRanking,
  disabled,
  onApply,
}: AnointButtonsProps): JSX.Element {
  const [open, setOpen] = useState<number>();
  const notables = useMemo(() => treeNotablesOf(tree), [tree]);
  const shown = Math.min(slotCount, anoints.length + 1);
  return (
    <>
      {Array.from({ length: shown }, (_unused, slot) => (
        <button
          key={slot}
          type="button"
          disabled={disabled}
          onClick={() => {
            setOpen(slot);
          }}
        >
          {buttonLabel(slot)}
        </button>
      ))}
      {open !== undefined && (
        <AnointDialog
          game={game}
          slot={open}
          current={anoints[open]}
          notables={notables}
          buildRevision={buildRevision}
          anointRanking={anointRanking}
          onApply={onApply}
          onClose={() => {
            setOpen(undefined);
          }}
        />
      )}
    </>
  );
}

export { AnointButtons };
