// Upstream two-column Skills tab: left column (Skill set bar, Socket Groups list, Usage Tips,
// Gem Options), right pane (selected socket group details).

// Zero and one defaults read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import "./skills/list/skills.css";
import type { BuildView, Game, GemOption, IpcClient } from "../backend/types";
import type { GemRanker, RankGems } from "./skills/ranking/format-rank";
import type { LoadChosenGemLevel, PreviewSkillEdit } from "./skills/preview/skill-edit-preview";
import { useEffect, useMemo, useRef } from "react";
import type { BuildEdits } from "../state/edits/use-build-edits";
import { GemTooltipProvider } from "../assets/ui-art/gem-tooltip/GemTooltipProvider";
import type { JSX } from "react";
import { SkillEditPreviewContext } from "./skills/preview/skill-edit-preview";
import { SkillGroupCard } from "./skills/SkillGroupCard";
import { SkillsSideColumn } from "./skills/list/SkillsSideColumn";
import { useGameList } from "./use-game-list";
import { useSkillsTab } from "./skills/list/use-skills-tab";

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
  /** The stat changes of a skill edit, for the stat comparisons of the tooltips. */
  readonly previewSkillEdit?: PreviewSkillEdit | undefined;
  /** The level of a gem that a gem slot chooses, for the gem tooltips of the gem list. */
  readonly getChosenGemLevel: LoadChosenGemLevel;
  readonly rankGems: RankGems;
  /** Changes with each build edit. */
  readonly buildRevision: number;
}

/**
 * Upstream two-column master-detail Skills tab: left sidebar column for Skill set selector,
 * Socket Groups list, Usage Tips, and Gem Options; right pane for the selected group's details.
 */
function SkillsTab(props: SkillsTabProps): JSX.Element {
  const {
    assetRevision = 0,
    build,
    game,
    loaded,
    edits,
    listGems,
    rankGems,
    buildRevision,
  } = props;
  const gems = useGameList(listGems, game, { enabled: build !== undefined, loaded });
  const characterLevel = build?.level ?? 1;
  const tab = useSkillsTab(build, game, edits);
  const detailRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (tab.focusGemTick > 0) {
      detailRef.current?.querySelector<HTMLElement>("[data-gem-name-input]")?.focus();
    }
  }, [tab.focusGemTick]);

  const ranker = useMemo<GemRanker>(
    () => ({
      buildRevision,
      game,
      rank: rankGems,
      visibility: { characterLevel, options: tab.options },
    }),
    [buildRevision, characterLevel, game, rankGems, tab.options],
  );
  const previewSource = useMemo(
    () => ({
      load: props.previewSkillEdit,
      loadGemLevel: props.getChosenGemLevel,
      revision: buildRevision,
    }),
    [buildRevision, props.getChosenGemLevel, props.previewSkillEdit],
  );

  return (
    <section aria-label="Skills" className="tab-panel">
      <GemTooltipProvider
        getGemTooltip={props.getGemTooltip}
        revision={`${assetRevision}:${String(loaded)}:${ranker.buildRevision}`}
      >
        <div className="skills-layout">
          <SkillsSideColumn
            build={build}
            game={game}
            buildRevision={buildRevision}
            options={tab.options}
            edits={edits}
            tab={tab}
            getSkillGroupGemStates={props.getSkillGroupGemStates}
          />
          <SkillEditPreviewContext value={previewSource}>
            <div className="skills-detail" ref={detailRef}>
              {tab.selectedGroup !== undefined && tab.selectedIndex !== undefined && (
                <SkillGroupCard
                  key={tab.selectedIndex}
                  group={tab.selectedGroup}
                  groupIndex={tab.selectedIndex}
                  evaluated={build?.evaluated ?? false}
                  gems={gems}
                  ranker={ranker}
                  slotImbuedElsewhere={tab.slotImbuedElsewhere}
                  loadGemStates={props.getSkillGroupGemStates}
                  buildRevision={buildRevision}
                  onToggleGroup={edits.handleToggleGroup}
                  onToggleGem={edits.handleToggleGem}
                  onSetFullDps={edits.handleSetSkillGroupFullDps}
                  onSetImbuedSupport={edits.handleSetImbuedSupport}
                  game={game}
                  onOptimiseSockets={edits.handleOptimiseSockets}
                  onUpdateGroup={edits.handleUpdateSkillGroup}
                  onAddGem={edits.handleAddGem}
                  onReplaceGem={edits.handleReplaceGem}
                  onRemoveGem={edits.handleRemoveGem}
                  onUpdateGem={edits.handleUpdateGem}
                  noteEdits={edits}
                />
              )}
            </div>
          </SkillEditPreviewContext>
        </div>
      </GemTooltipProvider>
    </section>
  );
}

export { SkillsTab };
