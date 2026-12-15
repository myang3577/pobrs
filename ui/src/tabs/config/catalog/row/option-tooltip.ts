// The tooltip of a config option of upstream `ConfigTab`, which the Compare tab shows as well.

import type { BuildView } from "../../../../backend/types";
import type { ConfigChoice } from "../../../../backend/types/config";
import type { VisibleOption } from "../visible-sections";

const FULL_PERCENT = 100;
const LOW_LIFE_PERCENT = 50;
const NONE = 0;
const INVALID = "This config option is conditional with missing source and is invalid.";

interface TooltipLine {
  readonly text: string;
  readonly tone: "danger" | "plain" | "tip";
}

/** The help text with the life thresholds of the build. */
function helpText(tooltip: string | null, build: BuildView): string | undefined {
  const fullLife = build.stats["FullLifePercentage"] ?? FULL_PERCENT;
  const lowLife = build.stats["LowLifePercentage"] ?? LOW_LIFE_PERCENT;
  return tooltip
    ?.replace("{full_life}", String(fullLife))
    .replace("{low_life_reserved}", String(FULL_PERCENT - lowLife));
}

function lineIf(shown: boolean, line: TooltipLine): readonly TooltipLine[] {
  if (shown) {
    return [line];
  }
  return [];
}

/**
 * The lines of the tooltip of upstream, without the stat change. An open list shows the help of the
 * pointed entry.
 */
function tooltipLines(
  row: Pick<VisibleOption, "invalid" | "option">,
  build: BuildView,
  choice: ConfigChoice | undefined,
): readonly TooltipLine[] {
  const { option, invalid } = row;
  const help = helpText(choice?.tooltip ?? option.tooltip, build) ?? "";
  const sources = build.config_condition_sources[option.id] ?? [];
  return [
    ...lineIf(help !== "", { text: help, tone: "plain" }),
    ...lineIf(sources.length > NONE, {
      text: `Already active from: ${sources.join(", ")}`,
      tone: "tip",
    }),
    ...lineIf(invalid, { text: INVALID, tone: "danger" }),
  ];
}

export { tooltipLines };
