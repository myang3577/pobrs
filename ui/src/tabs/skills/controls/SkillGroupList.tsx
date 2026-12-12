// Zero groups and 1-based group numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game, GemOption, IpcClient } from "../../../backend/types";
import type { ComponentProps, JSX } from "react";
import type { BuildEdits } from "../../../state/use-build-edits";
import type { GameList } from "../../use-game-list";
import { GemTooltipProvider } from "../../../assets/ui-art/gem-tooltip/GemTooltipProvider";
import { SkillGroupCard } from "../SkillGroupCard";
import { SkillGroupPasteControl } from "./SkillGroupPasteControl";
import { hasImbuedElsewhere } from "../imbued-slot";
import { useMemo } from "react";
import { withKeys } from "../../with-keys";

interface SkillGroupListProps {
  readonly assetRevision?: number | undefined;
  readonly build: BuildView | undefined;
  readonly game: Game;
  readonly loaded?: boolean | undefined;
  readonly gems: GameList<GemOption>;
  readonly ranker: ComponentProps<typeof SkillGroupCard>["ranker"];
  readonly edits: BuildEdits;
  readonly getGemTooltip: IpcClient["getGemTooltip"];
  /** Opens the editor of the build planner note of a gem (`PoE` 2). */
  readonly onEditGemNote?: ComponentProps<typeof SkillGroupCard>["onEditGemNote"];
}

/** Paste Group and the skill group cards, with one gem tooltip cache for all gem hover cards. */
function SkillGroupList({
  assetRevision = 0,
  build,
  game,
  loaded = false,
  gems,
  ranker,
  edits,
  getGemTooltip,
  onEditGemNote,
}: SkillGroupListProps): JSX.Element {
  const groups = build?.skills ?? [];
  const order = useMemo(
    () => ({
      count: groups.length,
      onDuplicate: edits.handleDuplicateSkillGroup,
      onMove: edits.handleMoveSkillGroup,
    }),
    [edits, groups.length],
  );
  return (
    <GemTooltipProvider
      getGemTooltip={getGemTooltip}
      revision={`${assetRevision}:${String(loaded)}:${ranker.buildRevision}`}
    >
      <SkillGroupPasteControl canEdit={build !== undefined} onPaste={edits.handlePasteSkillGroup} />
      {groups.length === 0 && <p className="muted">No skills.</p>}
      {withKeys(groups, (group) => group.slot ?? "none").map(({ key, item }, groupIndex) => (
        <SkillGroupCard
          key={key}
          group={item}
          groupIndex={groupIndex}
          isMain={build?.main_socket_group === groupIndex + 1}
          order={order}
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
          onEditGemNote={onEditGemNote}
        />
      ))}
    </GemTooltipProvider>
  );
}

export { SkillGroupList };
