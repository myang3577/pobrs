// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, Game, GemOption, IpcClient } from "../backend/types";
import type { GemRanker, RankGems } from "./skills/ranking/format-rank";
import { AddSkillGroupForm } from "./skills/AddSkillGroupForm";
import type { BuildEdits } from "../state/edits/use-build-edits";
import { GemOptionsSection } from "./skills/options/GemOptionsSection";
import type { JSX } from "react";
import { NEW_TAB_GEM_OPTIONS } from "./skills/options/gem-option-choices";
import { SetSelector } from "./sets/SetSelector";
import { SkillGroupList } from "./skills/controls/SkillGroupList";
import { useGameList } from "./use-game-list";
import { useMemo } from "react";

interface SkillsTabProps {
  readonly assetRevision?: number | undefined;
  readonly build: BuildView | undefined;
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly edits: BuildEdits;
  readonly listGems: (game: Game) => Promise<readonly GemOption[]>;
  readonly getGemTooltip: IpcClient["getGemTooltip"];
  readonly getSkillGroupGemStates: IpcClient["getSkillGroupGemStates"];
  readonly rankGems: RankGems;
  /** Changes with each build edit. */
  readonly buildRevision: number;
}

/**
 * Skill groups of the active skill set with add, paste, order, delete, and add gem controls, and
 * the Gem Options of the build.
 */
function SkillsTab({
  assetRevision,
  build,
  game,
  loaded,
  edits,
  listGems,
  getGemTooltip,
  getSkillGroupGemStates,
  rankGems,
  buildRevision,
}: SkillsTabProps): JSX.Element {
  const gems = useGameList(listGems, game, { enabled: build !== undefined, loaded });
  const options = build?.gem_options ?? NEW_TAB_GEM_OPTIONS;
  const characterLevel = build?.level ?? 1;
  const ranker = useMemo<GemRanker>(
    () => ({
      buildRevision,
      game,
      rank: rankGems,
      visibility: { characterLevel, options },
    }),
    [buildRevision, characterLevel, game, options, rankGems],
  );
  return (
    <section aria-label="Skills" className="tab-panel">
      <SetSelector
        kind="skill_set"
        label="Skill Set"
        sets={build?.skill_sets ?? []}
        active={build?.active_skill_set ?? 1}
        onSelect={edits.handleSetActiveSkillSet}
        onCreate={edits.handleCreateSet}
        onDuplicate={edits.handleDuplicateSet}
        onRename={edits.handleRenameSet}
        onDelete={edits.handleDeleteSet}
        onMove={edits.handleMoveSet}
      />
      <AddSkillGroupForm
        canEdit={build !== undefined}
        game={game}
        onAddGroup={edits.handleAddSkillGroup}
      />
      <SkillGroupList
        assetRevision={assetRevision}
        build={build}
        game={game}
        loaded={loaded}
        gems={gems}
        ranker={ranker}
        edits={edits}
        getGemTooltip={getGemTooltip}
        getSkillGroupGemStates={getSkillGroupGemStates}
      />
      {build !== undefined && (
        <GemOptionsSection game={game} options={options} onChange={edits.handleSetGemOptions} />
      )}
    </section>
  );
}

export { SkillsTab };
