// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { GemIcon } from "../../../assets/ui-art/GemIcon";
import type { GemOption } from "../../../backend/types";
import type { JSX } from "react";
import { filterLabel } from "./gem-filters";

interface GemPickerRowProps {
  readonly gem: GemOption;
  readonly onPick: (gem: GemOption) => void;
  /** The gem comes under the pointer or gets the focus. */
  readonly onHover: (gem: GemOption) => void;
  /** The pointer or the focus leaves the gem. */
  readonly onLeave: () => void;
}

function kindLabel(gem: GemOption): string {
  if (gem.is_support) {
    return filterLabel("support");
  }
  return filterLabel("active");
}

/** One gem of the gem browser: its color, icon, name, kind, and color name. */
function GemPickerRow({ gem, onPick, onHover, onLeave }: GemPickerRowProps): JSX.Element {
  return (
    <li>
      <button
        type="button"
        onClick={() => {
          onPick(gem);
        }}
        onMouseEnter={() => {
          onHover(gem);
        }}
        onMouseLeave={onLeave}
        onFocus={() => {
          onHover(gem);
        }}
        onBlur={onLeave}
      >
        <span className={`gem-dot gem-dot-${gem.color}`} aria-hidden="true" />
        <GemIcon nameSpec={gem.name} skillId={gem.skill_id} />
        <span className={`gem-color-${gem.color}`}>{gem.name}</span>{" "}
        <span className="badge">{kindLabel(gem)}</span>{" "}
        <span className="muted">{filterLabel(gem.color)}</span>
      </button>
    </li>
  );
}

export { GemPickerRow };
