// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  MAX_RANK_LEVEL,
  MAX_RANK_QUALITY,
  RANK_STATS,
  RANK_STAT_LABELS,
  SPECIAL_LABELS,
  SPECIAL_TAGS,
} from "./format-rank";
import type { RankOptions, SpecialTag } from "./format-rank";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { RankOverrideField } from "./RankOverrideField";

interface RankSettingsProps {
  readonly game: Game;
  readonly groupTitle: string;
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

/** Metric list, quick filter chips, and level and quality overrides of an active ranking. */
function RankSettings({ game, groupTitle, options, onChange }: RankSettingsProps): JSX.Element {
  return (
    <>
      <select
        aria-label={`Rank metric for ${groupTitle}`}
        value={options.stat}
        onChange={(event) => {
          const stat = RANK_STATS.find((entry) => entry === event.target.value);
          onChange({ ...options, stat: stat ?? options.stat });
        }}
      >
        {RANK_STATS.map((stat) => (
          <option key={stat} value={stat}>
            {RANK_STAT_LABELS[stat]}
          </option>
        ))}
      </select>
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
        key={`level:${options.level}`}
        caption="Lv"
        label={`Ranked gem level for ${groupTitle}`}
        min={1}
        max={MAX_RANK_LEVEL}
        placeholder="max"
        value={options.level}
        onCommit={(level) => {
          onChange({ ...options, level });
        }}
      />
      <RankOverrideField
        key={`quality:${options.quality}`}
        caption="Q"
        label={`Ranked gem quality for ${groupTitle}`}
        min={0}
        max={MAX_RANK_QUALITY}
        placeholder="0"
        value={options.quality}
        onCommit={(quality) => {
          onChange({ ...options, quality });
        }}
      />
    </>
  );
}

export { RankSettings };
export type { RankSettingsProps };
