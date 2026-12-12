// Demo version of `toggle_item_mod_line`: a `{disabled}` tag on a line of the item text.

import type { BuildView } from "../../types";
import { updateItemById } from "../item-pool";

const DISABLED = "{disabled}";

function toggled(line: string): string {
  if (line.includes(DISABLED)) {
    return line.replace(DISABLED, "");
  }
  return `${DISABLED}${line.trimStart()}`;
}

/** `build` with the line at index `target` of item `itemId` turned off, or on when it is off. */
function toggleModLine(build: BuildView, itemId: number, target: number): BuildView {
  const raw = build.all_items.find((item) => item.id === itemId)?.raw;
  if (raw === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  const lines = raw.split(/\r?\n/u);
  if ((lines[target] ?? "").trim() === "") {
    throw new Error(`modifier line ${target} not found`);
  }
  const next = lines.map((line, index) => {
    if (index === target) {
      return toggled(line);
    }
    return line;
  });
  return updateItemById(build, itemId, next.join("\n"));
}

export { toggleModLine };
