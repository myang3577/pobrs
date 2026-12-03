// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { filterGems, filterLabel } from "./gem-filters";
import { gameListNotice, noticeRole } from "../use-game-list";
import { useMemo, useState } from "react";
import type { GameList } from "../use-game-list";
import type { GemFilter } from "./gem-filters";
import { GemFilterControls } from "./GemFilterControls";
import type { GemOption } from "../../backend/types";
import type { JSX } from "react";

const MAX_SHOWN = 100;

const INITIAL_FILTER: GemFilter = { color: "all", kind: "all", query: "" };

interface GemPickerProps {
  readonly groupTitle: string;
  readonly gems: GameList<GemOption>;
  readonly onPick: (gem: GemOption) => void;
}

function kindLabel(gem: GemOption): string {
  if (gem.is_support) {
    return filterLabel("support");
  }
  return filterLabel("active");
}

/** Searchable list of gems. Choosing one passes it to the add gem form. */
function GemPicker({ groupTitle, gems, onPick }: GemPickerProps): JSX.Element {
  const [filter, setFilter] = useState(INITIAL_FILTER);
  const matches = useMemo(() => filterGems(gems.items, filter), [gems, filter]);
  const notice = gameListNotice(gems, "gems");
  return (
    <div className="gem-picker">
      <GemFilterControls groupTitle={groupTitle} filter={filter} onChange={setFilter} />
      {notice !== undefined && (
        <p className="muted" role={noticeRole(gems)}>
          {notice}
        </p>
      )}
      {gems.items.length > 0 && matches.length === 0 && <p className="muted">No matching gems.</p>}
      <ul className="gem-list" aria-label={`Gems for ${groupTitle}`}>
        {matches.slice(0, MAX_SHOWN).map((gem) => (
          <li key={`${gem.skill_id}:${gem.is_support}`}>
            <button
              type="button"
              onClick={() => {
                onPick(gem);
              }}
            >
              <span className={`gem-dot gem-dot-${gem.color}`} aria-hidden="true" />
              {gem.name} <span className="badge">{kindLabel(gem)}</span>{" "}
              <span className="muted">{filterLabel(gem.color)}</span>
            </button>
          </li>
        ))}
      </ul>
      {matches.length > MAX_SHOWN && (
        <p className="muted">
          Showing {MAX_SHOWN} of {matches.length} gems. Refine the search.
        </p>
      )}
    </div>
  );
}

export { GemPicker };
