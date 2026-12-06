// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game, GemOption } from "../backend/types";
import type { RankSupportGems, SupportRanker } from "./skills/ranking/format-rank";
import { AddSkillGroupForm } from "./skills/AddSkillGroupForm";
import type { BuildEdits } from "../state/use-build-edits";
import type { JSX } from "react";
import { SetSelector } from "./sets/SetSelector";
import { SkillGroupCard } from "./skills/SkillGroupCard";
import { hasImbuedElsewhere } from "./skills/imbued-slot";
import { useGameList } from "./use-game-list";
import { useMemo } from "react";
import { withKeys } from "./with-keys";

interface SkillsTabProps {
  readonly build: BuildView | undefined;
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly edits: BuildEdits;
  readonly listGems: (game: Game) => Promise<readonly GemOption[]>;
  readonly rankSupportGems: RankSupportGems;
  /** Changes with each build edit. */
  readonly buildRevision: number;
}

/** Skill groups of the active skill set with add/delete group, Full DPS, and add gem controls. */
function SkillsTab({
  build,
  game,
  loaded,
  edits,
  listGems,
  rankSupportGems,
  buildRevision,
}: SkillsTabProps): JSX.Element {
  const groups = build?.skills ?? [];
  const gems = useGameList(listGems, game, { enabled: build !== undefined, loaded });
  const ranker = useMemo<SupportRanker>(
    () => ({ buildRevision, game, rank: rankSupportGems }),
    [buildRevision, game, rankSupportGems],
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
      />
      <AddSkillGroupForm canEdit={build !== undefined} onAddGroup={edits.handleAddSkillGroup} />
      {groups.length === 0 && <p className="muted">No skills.</p>}
      {withKeys(groups, (group) => group.slot ?? "none").map(({ key, item }, groupIndex) => (
        <SkillGroupCard
          key={key}
          group={item}
          groupIndex={groupIndex}
          gems={gems}
          ranker={ranker}
          slotImbuedElsewhere={hasImbuedElsewhere(groups, groupIndex)}
          onToggleGroup={edits.handleToggleGroup}
          onToggleGem={edits.handleToggleGem}
          onSetFullDps={edits.handleSetSkillGroupFullDps}
          onSetImbuedSupport={edits.handleSetImbuedSupport}
          game={game}
          onRemoveGroup={edits.handleRemoveSkillGroup}
          onUpdateGroup={edits.handleUpdateSkillGroup}
          onAddGem={edits.handleAddGem}
          onRemoveGem={edits.handleRemoveGem}
          onUpdateGem={edits.handleUpdateGem}
          onSetGemSkillPart={edits.handleSetGemSkillPart}
        />
      ))}
    </section>
  );
}

export { SkillsTab };
