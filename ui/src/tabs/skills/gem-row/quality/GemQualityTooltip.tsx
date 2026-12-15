import { GemTooltipLines } from "../../../../assets/ui-art/gem-tooltip/GemTooltipCard";
import type { GemTooltipState } from "../../../../assets/ui-art/gem-tooltip/gem-tooltip-loader";
import type { GemView } from "../../../../backend/types/gems";
import type { JSX } from "react";
import { StatCompareTooltip } from "../../preview/StatCompareTooltip";
import { useAssetManifest } from "../../../../assets/ui-art/resolvers/asset-context-state";
import { useGemTooltip } from "../../../../assets/ui-art/gem-tooltip/gem-tooltip-loader";

const NONE = 0;

/** The quality stats of each skill of the gem at +20% quality. None until the tooltip loads. */
function qualityLines(state: GemTooltipState): JSX.Element | undefined {
  if (state.status !== "ready" || state.tooltip.quality_lines.length === NONE) {
    return undefined;
  }
  const { color, quality_lines: lines } = state.tooltip;
  return <GemTooltipLines lines={lines} color={color} />;
}

interface GemQualityTooltipProps {
  readonly gem: GemView;
  readonly level: number;
  readonly groupIndex: number;
  readonly gemIndex: number;
}

/**
 * The tooltip of the quality of a gem (`slot.quality.tooltipFunc`): the quality stats of each
 * skill of the gem at +20% quality, then the stat changes of quality 20.
 */
function GemQualityTooltip({
  gem,
  level,
  groupIndex,
  gemIndex,
}: GemQualityTooltipProps): JSX.Element | undefined {
  const { game } = useAssetManifest();
  const state = useGemTooltip(game, {
    level,
    nameSpec: gem.name_spec,
    quality: gem.quality ?? NONE,
    skillId: gem.skill_id,
  });
  return (
    <StatCompareTooltip
      kind="gem_quality"
      groupIndex={groupIndex}
      gemIndex={gemIndex}
      heading="Setting to 20 quality will give you"
    >
      {qualityLines(state)}
    </StatCompareTooltip>
  );
}

export { GemQualityTooltip };
