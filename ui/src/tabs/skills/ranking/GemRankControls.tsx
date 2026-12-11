// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { RankSettings } from "./RankSettings";
import type { RankSettingsProps } from "./RankSettings";

/** The Rank gems toggle and, while it is on, the ranking settings. */
function GemRankControls({ game, groupTitle, options, onChange }: RankSettingsProps): JSX.Element {
  return (
    <div className="form-row gem-rank-controls">
      <label className="check">
        <input
          type="checkbox"
          aria-label={`Rank gems for ${groupTitle}`}
          checked={options.enabled}
          onChange={(event) => {
            onChange({ ...options, enabled: event.target.checked });
          }}
        />
        Rank gems
      </label>
      {options.enabled && (
        <RankSettings game={game} groupTitle={groupTitle} options={options} onChange={onChange} />
      )}
    </div>
  );
}

export { GemRankControls };
