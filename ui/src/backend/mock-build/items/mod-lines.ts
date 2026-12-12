// Demo version of `toggle_item_mod_line`: a `{disabled}` tag on the matching line of the item text.

import type { BuildView } from "../../types";
import type { CardLineRef } from "../../types/commands";
import { updateItemById } from "../item-pool";

const TAGS = /^(?:\{[^}]*\})*/u;
const DISABLED = "{disabled}";

/** The text of `line` without its tags. */
function untagged(line: string): string {
  return line.trim().replace(TAGS, "").trim();
}

function toggled(line: string): string {
  if (line.includes(DISABLED)) {
    return line.replace(DISABLED, "");
  }
  return `${DISABLED}${line.trimStart()}`;
}

/** `build` with the line `ref` of item `itemId` turned off, or on when it is off. */
function toggleModLine(build: BuildView, itemId: number, ref: CardLineRef): BuildView {
  const raw = build.all_items.find((item) => item.id === itemId)?.raw;
  if (raw === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  const lines = raw.split("\n");
  const matches = lines.flatMap((line, index) => {
    const text = untagged(line);
    if (text === ref.text || text === ref.range_text) {
      return [index];
    }
    return [];
  });
  const target = matches[ref.occurrence];
  if (target === undefined) {
    throw new Error(`modifier line '${ref.text}' not found`);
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
