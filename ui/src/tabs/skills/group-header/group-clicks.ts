// Mouse shortcuts of a skill group header (`SkillListControl:OnHoverKeyUp`).

// React mouse events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { MouseEvent } from "react";

/** The edits that the shortcuts make. */
interface GroupClickActions {
  readonly toggleEnabled: () => void;
  readonly toggleFullDps: () => void;
  readonly setMain: () => void;
}

/** Whether the click is on a control of the header, which keeps its own click. */
function onControl(event: MouseEvent): boolean {
  return event.target instanceof Element && event.target.closest("input, button, select") !== null;
}

/** Ctrl+Click enables or disables the group. */
function handleGroupClick(event: MouseEvent, actions: GroupClickActions): void {
  if ((event.ctrlKey || event.metaKey) && !onControl(event)) {
    event.preventDefault();
    actions.toggleEnabled();
  }
}

/**
 * Right click makes the group the main skill group, and Ctrl+Right click includes it in Full DPS
 * or excludes it. macOS reports Ctrl+Click as a context menu of the main button, which is the
 * Ctrl+Click of upstream.
 */
function handleGroupContextMenu(event: MouseEvent, actions: GroupClickActions): void {
  if (onControl(event)) {
    return;
  }
  event.preventDefault();
  const mainButton = 0;
  if (event.button === mainButton) {
    actions.toggleEnabled();
  } else if (event.ctrlKey || event.metaKey) {
    actions.toggleFullDps();
  } else {
    actions.setMain();
  }
}

/** The usage tips of upstream, without the clipboard tip, which the Copy button shows. */
const GROUP_CLICK_TIPS =
  "Ctrl+Click to enable or disable the group. Ctrl+Right click to include it in or exclude it " +
  "from Full DPS. Right click to set it as the main skill group.";

export { GROUP_CLICK_TIPS, handleGroupClick, handleGroupContextMenu };
export type { GroupClickActions };
