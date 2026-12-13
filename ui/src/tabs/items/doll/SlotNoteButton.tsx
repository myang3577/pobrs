// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { PlannerNoteEdits } from "../../../shared/planner-note/use-planner-note";
import { usePlannerNoteEditor } from "../../../shared/planner-note/use-planner-note";

/** The slots that the game inventory has (`data.buildFileInventorySlotMap`). */
const PLANNER_SLOTS: ReadonlySet<string> = new Set([
  "Weapon 1",
  "Weapon 2",
  "Helmet",
  "Amulet",
  "Ring 1",
  "Ring 2",
  "Gloves",
  "Boots",
  "Belt",
  "Flask 1",
  "Flask 2",
  "Charm 1",
  "Charm 2",
  "Charm 3",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Trinket",
  "Ring 3",
  "Weapon 1 Set 3",
  "Weapon 2 Set 3",
  "Body Armour",
]);

interface SlotNoteButtonProps {
  /** The selected slot. */
  readonly slot: string;
  readonly edits: PlannerNoteEdits;
}

/**
 * The button that edits the build planner note of the selected item slot of a `PoE` 2 build
 * (`ItemSlotControl.lua:43-56`). Only the slots of the game inventory have one.
 */
function SlotNoteButton({ slot, edits }: SlotNoteButtonProps): JSX.Element | undefined {
  const notes = usePlannerNoteEditor(edits);
  if (!PLANNER_SLOTS.has(slot)) {
    return undefined;
  }
  return (
    <>
      <button
        type="button"
        aria-label={`Build planner note of ${slot}`}
        title="Add a note for this item slot"
        onClick={() => {
          notes.edit({ kind: "slot", slot }, slot);
        }}
      >
        ~
      </button>
      {notes.element}
    </>
  );
}

export { SlotNoteButton };
