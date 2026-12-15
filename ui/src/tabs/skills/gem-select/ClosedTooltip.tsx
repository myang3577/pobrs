// Inline props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { GemHoverPreview } from "../../../assets/ui-art/GemHoverPreview";
import type { GemView } from "../../../backend/types";
import type { JSX } from "react";

/** Upstream `toolTipText` of `GemSelectControl.lua`. */
const SEARCH_HINT =
  "Prefix tag searches with a colon and exclude tags with a dash. e.g. :fire:lightning:-cold:area";

const GEM_LEVEL_DEFAULT = 1;
const GEM_QUALITY_DEFAULT = 0;

interface ClosedTooltipProps {
  /** The gem of the slot. `undefined` for the slot after the last gem. */
  readonly gem: GemView | undefined;
  readonly groupIndex: number;
  readonly gemIndex: number;
}

/** The tooltip of a closed gem combobox: the gem tooltip, or the search hint of an empty slot. */
function ClosedTooltip({ gem, groupIndex, gemIndex }: ClosedTooltipProps): JSX.Element {
  if (gem === undefined) {
    return (
      <div className="gem-hover-preview gem-select-hint" role="tooltip">
        {SEARCH_HINT}
      </div>
    );
  }
  return (
    <GemHoverPreview
      nameSpec={gem.name_spec}
      skillId={gem.skill_id ?? undefined}
      level={gem.level ?? GEM_LEVEL_DEFAULT}
      quality={gem.quality ?? GEM_QUALITY_DEFAULT}
      socket={{ gem_index: gemIndex, group_index: groupIndex }}
    />
  );
}

export { ClosedTooltip };
