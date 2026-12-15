// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { StatCompareTooltip } from "../preview/StatCompareTooltip";
import { useHover } from "../preview/use-hover";

interface GroupEnabledToggleProps {
  readonly game: Game;
  readonly enabled: boolean;
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
}

/** The heading of the stat changes of the group toggle (`PoE` 2 `groupEnabled.tooltipFunc`). */
function toggleHeading(enabled: boolean): string {
  if (enabled) {
    return "Disabling this group will give you";
  }
  return "Enabling this group will give you";
}

/** `Enabled:` of a skill group. In `PoE` 2 its tooltip compares the stats of the toggle. */
function GroupEnabledToggle({
  game,
  enabled,
  groupIndex,
  groupTitle,
  onToggleGroup,
}: GroupEnabledToggleProps): JSX.Element {
  const hover = useHover();
  return (
    // The tooltip follows the hover and the focus of the check box inside.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <label
      className="gem-field skill-hover"
      onMouseEnter={hover.handleShow}
      onMouseLeave={hover.handleHide}
      onFocus={hover.handleShow}
      onBlur={hover.handleHide}
    >
      Enabled:{" "}
      <input
        type="checkbox"
        checked={enabled}
        aria-label={`Enable skill group ${groupTitle}`}
        onChange={() => {
          void onToggleGroup(groupIndex);
        }}
      />
      {game === "poe2" && hover.open && (
        <StatCompareTooltip
          kind="toggle_group"
          groupIndex={groupIndex}
          heading={toggleHeading(enabled)}
        />
      )}
    </label>
  );
}

export { GroupEnabledToggle };
