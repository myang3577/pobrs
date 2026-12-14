import type { GemEffectTooltip, GemView } from "../../../backend/types/gems";
import type { GemTooltipState } from "../../../assets/ui-art/gem-tooltip/gem-tooltip-loader";
import type { JSX } from "react";
import { StatCompareTooltip } from "../preview/StatCompareTooltip";
import { statLines } from "../../../assets/ui-art/gem-tooltip/gem-tooltip-format";
import { useAssetManifest } from "../../../assets/ui-art/resolvers/asset-context-state";
import { useGemTooltip } from "../../../assets/ui-art/gem-tooltip/gem-tooltip-loader";

/** The quality that the tooltip describes, as upstream. */
const PREVIEW_QUALITY = 20;

const NONE = 0;

/** The skills of the gem that have quality stats. None until the gem tooltip loads. */
function qualityEffects(state: GemTooltipState): readonly GemEffectTooltip[] {
  if (state.status !== "ready") {
    return [];
  }
  return state.tooltip.effects.filter((effect) => effect.quality_stats.length > NONE);
}

/** The quality stats of each skill at +20% quality. `undefined` without quality stats. */
function qualityLines(effects: readonly GemEffectTooltip[]): JSX.Element[] | undefined {
  if (effects.length === NONE) {
    return undefined;
  }
  return effects.map((effect) => (
    <div key={effect.skill_id}>
      <div className="gem-tooltip-effect-name">{effect.name}</div>
      <div>At +20% Quality:</div>
      {statLines(effect.quality_stats).map((line) => (
        <div key={line}>{line}</div>
      ))}
    </div>
  ));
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
    quality: PREVIEW_QUALITY,
    skillId: gem.skill_id,
  });
  return (
    <StatCompareTooltip
      kind="gem_quality"
      groupIndex={groupIndex}
      gemIndex={gemIndex}
      heading="Setting to 20 quality will give you"
    >
      {qualityLines(qualityEffects(state))}
    </StatCompareTooltip>
  );
}

export { GemQualityTooltip };
