// The order of the item list of the demo build.

// The not-found index and the splice count read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView } from "../../types";

/** Moves item `itemId` before item `beforeId`, or to the end, like `AppState::move_item`. */
function moveItem(build: BuildView, itemId: number, beforeId: number | null): BuildView {
  const moved = build.all_items.find((item) => item.id === itemId);
  if (
    moved === undefined ||
    (beforeId !== null && !build.all_items.some((item) => item.id === beforeId))
  ) {
    throw new Error(`item ${itemId} or ${beforeId} not found in the active build`);
  }
  const rest = build.all_items.filter((item) => item.id !== itemId);
  const index = rest.findIndex((item) => item.id === beforeId);
  if (index === -1) {
    return { ...build, all_items: [...rest, moved] };
  }
  return { ...build, all_items: rest.toSpliced(index, 0, moved) };
}

export { moveItem };
