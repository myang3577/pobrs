// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { MAX_RANK_LEVEL, MAX_RANK_QUALITY, SPECIAL_LABELS, SPECIAL_TAGS } from "./format-rank";
import type { RankOptions, SpecialTag } from "./format-rank";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { RankOverrideField } from "./RankOverrideField";

interface RankSettingsProps {
  readonly game: Game;
  readonly groupTitle: string;
  /** Default gem quality of the Gem Options, the hint of an empty quality box. */
  readonly defaultQuality: number;
  readonly options: RankOptions;
  readonly onChange: (options: RankOptions) => void;
}

/** The chip filter after a click on `tag`. A second click on the same chip clears it. */
function toggledSpecial(current: SpecialTag | undefined, tag: SpecialTag): SpecialTag | undefined {
  if (current === tag) {
    return undefined;
  }
  return tag;
}

/**
 * Quick filter chips, and level and quality overrides of an active ranking. An empty override
 * uses the default of the Gem Options.
 */
function RankSettings({
  game,
  groupTitle,
  defaultQuality,
  options,
  onChange,
}: RankSettingsProps): JSX.Element {
  return (
    <div className="form-row gem-rank-controls">
      <span className="rank-chips">
        {SPECIAL_TAGS[game].map((tag) => (
          <button
            key={tag}
            type="button"
            aria-pressed={options.special === tag}
            onClick={() => {
              onChange({ ...options, special: toggledSpecial(options.special, tag) });
            }}
          >
            {SPECIAL_LABELS[tag]}
          </button>
        ))}
      </span>
      <RankOverrideField
        caption="Lv"
        label={`Ranked gem level for ${groupTitle}`}
        min={1}
        max={MAX_RANK_LEVEL}
        placeholder="default"
        value={options.level}
        onCommit={(level) => {
          onChange({ ...options, level });
        }}
      />
      <RankOverrideField
        caption="Q"
        label={`Ranked gem quality for ${groupTitle}`}
        min={0}
        max={MAX_RANK_QUALITY}
        placeholder={String(defaultQuality)}
        value={options.quality}
        onCommit={(quality) => {
          onChange({ ...options, quality });
        }}
      />
    </div>
  );
}

export { RankSettings };
