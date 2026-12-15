// DOM KeyboardEvent is mutable and rejected by prefer-readonly-parameter-types.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { KeyboardEvent } from "react";

/** Whether a keyboard event is a row deletion key (`Delete` or `Backspace`). */
function isDeleteKey(event: KeyboardEvent): boolean {
  return event.key === "Delete" || event.key === "Backspace";
}

/** Class name for a selectable item list row. */
function selectableRowClassName(selected: boolean): string {
  if (selected) {
    return "item-pool-row item-row-selected";
  }
  return "item-pool-row";
}

export { isDeleteKey, selectableRowClassName };
