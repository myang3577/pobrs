import { useChosenGemLevel, useSkillEditPreview } from "../../preview/skill-edit-preview";
import { GemHoverPreview } from "../../../../assets/ui-art/GemHoverPreview";
import type { GemOption } from "../../../../backend/types";
import type { JSX } from "react";
import { StatDiffSection } from "../../../../shared/StatDiffSection";

interface GemChoiceTooltipProps {
  readonly gem: GemOption;
  readonly groupIndex: number;
  /** The gem slot of the combobox. */
  readonly gemIndex: number;
  /** The default gem quality of the Gem Options. */
  readonly quality: number;
}

/**
 * The tooltip of a gem in the gem combobox list: the gem tooltip, and the stat changes of choosing
 * the gem in the slot (`GemSelectControl:Draw`, `Selecting this gem will give you:`). The gem
 * tooltip shows the gem at the level that the choice gives it (`ProcessGemLevel`), once it loads.
 */
function GemChoiceTooltip({
  gem,
  groupIndex,
  gemIndex,
  quality,
}: GemChoiceTooltipProps): JSX.Element | undefined {
  const level = useChosenGemLevel(gem.gem_id);
  const deltas = useSkillEditPreview("choose_gem", [groupIndex, gemIndex], gem.gem_id);
  if (level === undefined) {
    return undefined;
  }
  return (
    <GemHoverPreview
      nameSpec={gem.name}
      gemId={gem.gem_id}
      skillId={gem.skill_id}
      level={level}
      quality={quality}
    >
      {deltas !== undefined && (
        <StatDiffSection
          heading="Selecting this gem will give you"
          deltas={deltas}
          className="tree-diff"
        />
      )}
    </GemHoverPreview>
  );
}

export { GemChoiceTooltip };
