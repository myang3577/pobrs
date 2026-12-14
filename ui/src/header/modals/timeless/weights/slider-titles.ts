import type { TimelessModOption } from "../../../../backend/types";

// A short ternary picks the stat of the first slider.
/* oxlint-disable eslint/no-ternary */

const ONE_STAT = 1;
const NONE = "None";

/** Upstream's tooltip of a weight slider for the stat that it weighs. */
function sliderTitle(stat: string, unknown: string): string {
  if (stat === NONE) {
    return unknown;
  }
  return `This slider controls the weight of the following stat:\n        ${stat}`;
}

/** The stats of a passive that the sliders weigh. A total stat has no stat line of its own. */
function statLines(mod: TimelessModOption | undefined): readonly string[] {
  if (mod === undefined || mod.id.startsWith("total_")) {
    return [];
  }
  return mod.stat_lines;
}

/**
 * The tooltips of `Primary Node Weight` and `Secondary Node Weight` (`getLegionStatLabels`): the
 * stat of each slider for the passive of `Search for Node`.
 */
function sliderTitles(mod: TimelessModOption | undefined): {
  readonly primary: string;
  readonly secondary: string;
} {
  const lines = statLines(mod);
  const [first = NONE, second = NONE] = lines;
  const primary = lines.length === ONE_STAT ? lines.join(" + ") : first;
  return {
    primary: sliderTitle(
      primary,
      "For nodes with multiple stats this slider controls the weight of the first stat listed.",
    ),
    secondary: sliderTitle(
      second,
      "For nodes with multiple stats this slider controls the weight of the second stat listed.",
    ),
  };
}

export { sliderTitles };
