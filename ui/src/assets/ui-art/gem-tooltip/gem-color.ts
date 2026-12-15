import type { GemColor } from "../../../backend/types/gems";

/** The CSS class of a gem name in its attribute color. A missing color is neutral. */
function gemColorClass(color: GemColor | undefined): string {
  return `gem-color-${color ?? "none"}`;
}

export { gemColorClass };
