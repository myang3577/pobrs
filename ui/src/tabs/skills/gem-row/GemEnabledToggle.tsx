// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { GemView } from "../../../backend/types";
import type { JSX } from "react";
import { StatCompareTooltip } from "../preview/StatCompareTooltip";
import { useHover } from "../preview/use-hover";

interface GemEnabledToggleProps {
  readonly gem: GemView;
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
}

/** The heading of the stat changes of the gem toggle (`slot.enabled.tooltipFunc`). */
function toggleHeading(enabled: boolean): string {
  if (enabled) {
    return "Disabling this gem will give you";
  }
  return "Enabling this gem will give you";
}

/** `Enabled:` of a gem, with the stat changes of the toggle on hover. */
function GemEnabledToggle({
  gem,
  groupIndex,
  gemIndex,
  onToggleGem,
}: GemEnabledToggleProps): JSX.Element {
  const hover = useHover();
  return (
    // The tooltip follows the hover and the focus of the check box inside.
    <span
      className="skill-hover"
      onMouseEnter={hover.handleShow}
      onMouseLeave={hover.handleHide}
      onFocus={hover.handleShow}
      onBlur={hover.handleHide}
    >
      <input
        type="checkbox"
        checked={gem.enabled}
        disabled={gem.is_granted}
        aria-label={`Enable gem ${gem.name_spec}`}
        onChange={() => {
          void onToggleGem(groupIndex, gemIndex);
        }}
      />
      {hover.open && (
        <StatCompareTooltip
          kind="toggle_gem"
          groupIndex={groupIndex}
          gemIndex={gemIndex}
          heading={toggleHeading(gem.enabled)}
        />
      )}
    </span>
  );
}

export { GemEnabledToggle };
