// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { GemOption, SupportRankEntry } from "../../backend/types";
import { filterGems, filterLabel } from "./gem-filters";
import { gameListNotice, noticeRole } from "../use-game-list";
import { useMemo, useState } from "react";
import type { GameList } from "../use-game-list";
import type { GemFilter } from "./gem-filters";
import { GemFilterControls } from "./GemFilterControls";
import { GemHoverPreview } from "../../assets/ui-art/GemHoverPreview";
import { GemIcon } from "../../assets/ui-art/GemIcon";
import { INITIAL_RANK_OPTIONS } from "./ranking/format-rank";
import type { JSX } from "react";
import { RankedSupportList } from "./ranking/RankedSupportList";
import { SupportRankControls } from "./ranking/SupportRankControls";
import type { SupportRanker } from "./ranking/format-rank";

const MAX_SHOWN = 100;

const INITIAL_FILTER: GemFilter = { color: "all", kind: "all", query: "" };

interface GemPickerProps {
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly gems: GameList<GemOption>;
  readonly ranker: SupportRanker;
  readonly onPick: (gem: GemOption) => void;
  /** Whether a ranked support is being added. */
  readonly addingRanked: boolean;
  /** Adds a ranked support to the group at the level and quality of its evaluation. */
  readonly onAddRanked: (entry: SupportRankEntry) => void;
}

function kindLabel(gem: GemOption): string {
  if (gem.is_support) {
    return filterLabel("support");
  }
  return filterLabel("active");
}

/**
 * Searchable list of gems. With Rank supports on, it lists the compatible supports of the group
 * by their change of the selected stat instead.
 */
function GemPicker({
  groupIndex,
  groupTitle,
  gems,
  ranker,
  onPick,
  addingRanked,
  onAddRanked,
}: GemPickerProps): JSX.Element {
  const [filter, setFilter] = useState(INITIAL_FILTER);
  const [rankOptions, setRankOptions] = useState(INITIAL_RANK_OPTIONS);
  const [hoveredGem, setHoveredGem] = useState<GemOption>();
  const matches = useMemo(() => filterGems(gems.items, filter), [gems, filter]);
  const notice = gameListNotice(gems, "gems");
  const listed = !rankOptions.enabled;
  return (
    <div className="gem-picker">
      <GemFilterControls
        groupTitle={groupTitle}
        filter={filter}
        rankingSupports={rankOptions.enabled}
        onChange={setFilter}
      />
      <SupportRankControls
        game={ranker.game}
        groupTitle={groupTitle}
        options={rankOptions}
        onChange={setRankOptions}
      />
      {rankOptions.enabled && (
        <RankedSupportList
          ranker={ranker}
          groupIndex={groupIndex}
          groupTitle={groupTitle}
          options={rankOptions}
          filter={filter}
          adding={addingRanked}
          onAdd={onAddRanked}
        />
      )}
      {listed && notice !== undefined && (
        <p className="muted" role={noticeRole(gems)}>
          {notice}
        </p>
      )}
      {listed && gems.items.length > 0 && matches.length === 0 && (
        <p className="muted">No matching gems.</p>
      )}
      {listed && (
        <ul className="gem-list" aria-label={`Gems for ${groupTitle}`}>
          {matches.slice(0, MAX_SHOWN).map((gem) => (
            <li key={`${gem.skill_id}:${gem.is_support}`}>
              <button
                type="button"
                onClick={() => {
                  onPick(gem);
                }}
                onMouseEnter={() => {
                  setHoveredGem(gem);
                }}
                onMouseLeave={() => {
                  setHoveredGem(undefined);
                }}
                onFocus={() => {
                  setHoveredGem(gem);
                }}
                onBlur={() => {
                  setHoveredGem(undefined);
                }}
              >
                <span className={`gem-dot gem-dot-${gem.color}`} aria-hidden="true" />
                <GemIcon nameSpec={gem.name} skillId={gem.skill_id} />
                <span className={`gem-color-${gem.color}`}>{gem.name}</span>{" "}
                <span className="badge">{kindLabel(gem)}</span>{" "}
                <span className="muted">{filterLabel(gem.color)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {listed && hoveredGem !== undefined && (
        <GemHoverPreview
          nameSpec={hoveredGem.name}
          gemId={hoveredGem.gem_id}
          skillId={hoveredGem.skill_id}
          level={hoveredGem.default_level}
          quality={0}
        />
      )}
      {listed && matches.length > MAX_SHOWN && (
        <p className="muted">
          Showing {MAX_SHOWN} of {matches.length} gems. Refine the search.
        </p>
      )}
    </div>
  );
}

export { GemPicker };
