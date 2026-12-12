// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, Game, GemOption, IpcClient } from "../backend/types";
import type { GemRanker, RankGems } from "./skills/ranking/format-rank";
import { AddSkillGroupForm } from "./skills/AddSkillGroupForm";
import type { BuildEdits } from "../state/use-build-edits";
import type { JSX } from "react";
import { SetSelector } from "./sets/SetSelector";
import { SkillGroupList } from "./skills/controls/SkillGroupList";
import { useGameList } from "./use-game-list";
import { useMemo } from "react";
import { usePlannerNoteEditor } from "../shared/planner-note/use-planner-note";

interface SkillsTabProps {
  readonly assetRevision?: number | undefined;
  readonly build: BuildView | undefined;
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly edits: BuildEdits;
  readonly listGems: (game: Game) => Promise<readonly GemOption[]>;
  readonly getGemTooltip: IpcClient["getGemTooltip"];
  readonly rankGems: RankGems;
  /** Changes with each build edit. */
  readonly buildRevision: number;
}

/** `handler` for a `PoE` 2 build. Only `PoE` 2 builds have build planner notes. */
function poe2Only<THandler>(build: BuildView | undefined, handler: THandler): THandler | undefined {
  if (build?.game === "poe2") {
    return handler;
  }
  return undefined;
}

/** Skill groups of the active skill set with add, paste, order, delete, and add gem controls. */
function SkillsTab({
  assetRevision,
  build,
  game,
  loaded,
  edits,
  listGems,
  getGemTooltip,
  rankGems,
  buildRevision,
}: SkillsTabProps): JSX.Element {
  const gems = useGameList(listGems, game, { enabled: build !== undefined, loaded });
  const ranker = useMemo<GemRanker>(
    () => ({ buildRevision, game, rank: rankGems }),
    [buildRevision, game, rankGems],
  );
  const notes = usePlannerNoteEditor(edits);
  function handleEditGemNote(groupIndex: number, gemIndex: number): void {
    const name = build?.skills[groupIndex]?.gems[gemIndex]?.name_spec ?? "";
    notes.edit({ gem_index: gemIndex, group_index: groupIndex, kind: "gem" }, `Note: ${name}`);
  }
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
      />
      <AddSkillGroupForm canEdit={build !== undefined} onAddGroup={edits.handleAddSkillGroup} />
      <SkillGroupList
        assetRevision={assetRevision}
        build={build}
        game={game}
        loaded={loaded}
        gems={gems}
        ranker={ranker}
        edits={edits}
        getGemTooltip={getGemTooltip}
        onEditGemNote={poe2Only(build, handleEditGemNote)}
      />
      {notes.element}
    </section>
  );
}

export { SkillsTab };
