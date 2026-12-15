// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop, react-perf/jsx-no-new-function-as-prop */

import type { JSX, MouseEventHandler } from "react";
import { GemHoverPreview } from "../../../assets/ui-art/GemHoverPreview";
import { GemIcon } from "../../../assets/ui-art/GemIcon";
import type { GemView } from "../../../backend/types";
import { gemColorClass } from "../../../assets/ui-art/gem-tooltip/gem-tooltip-format";
import { useState } from "react";

function cellClass(highlighted: boolean): string {
  if (highlighted) {
    return "gem-name-cell gem-supporting";
  }
  return "gem-name-cell";
}

interface GemNameCellProps {
  readonly gem: GemView;
  readonly level: number;
  readonly quality: number;
  readonly groupIndex: number;
  readonly gemIndex: number;
  /** Whether the hovered gem supports this gem or this gem supports it. */
  readonly highlighted: boolean;
  /** Starts the support highlight of the other gems. */
  readonly onHover: (gemIndex: number) => void;
  /** Ends the support highlight. */
  readonly onHoverEnd: () => void;
  readonly onContextMenu: MouseEventHandler | undefined;
}

/**
 * The `Gem name:` cell of a gem row: the gem in its color with the gem tooltip on hover or focus.
 */
function GemNameCell({
  gem,
  level,
  quality,
  groupIndex,
  gemIndex,
  highlighted,
  onHover,
  onHoverEnd,
  onContextMenu,
}: GemNameCellProps): JSX.Element {
  const [hovered, setHovered] = useState(false);
  const skillId = gem.skill_id ?? undefined;
  function show(): void {
    setHovered(true);
    onHover(gemIndex);
  }
  function hide(): void {
    setHovered(false);
    onHoverEnd();
  }
  return (
    <td className={cellClass(highlighted)}>
      <button
        type="button"
        className={`gem-name ${gemColorClass(gem.color)}`}
        onMouseEnter={show}
        onMouseLeave={hide}
        onFocus={show}
        onBlur={hide}
        onContextMenu={onContextMenu}
      >
        <GemIcon nameSpec={gem.name_spec} skillId={skillId} />
        {gem.name_spec}
      </button>
      {hovered && (
        <GemHoverPreview
          nameSpec={gem.name_spec}
          skillId={skillId}
          level={level}
          quality={quality}
          socket={{ gem_index: gemIndex, group_index: groupIndex }}
        />
      )}
    </td>
  );
}

export { GemNameCell };
