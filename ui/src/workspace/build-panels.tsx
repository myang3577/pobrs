import { CalcsTab } from "../tabs/CalcsTab";
import { CompareTab } from "../tabs/compare/CompareTab";
import { ItemsTab } from "../tabs/ItemsTab";
import type { JSX } from "react";
import { PreviewTab } from "../tabs/preview/PreviewTab";
import { SkillsTab } from "../tabs/skills/SkillsTab";
import { TreePanel } from "../tree/TreePanel";
import type { WorkspaceProps } from "./props";
import { isGameLoaded } from "./props";

/** The panels of the tabs that show and edit the parts of a build, and the Compare tab. */
const PANELS: Readonly<
  Record<
    "Calcs" | "Compare" | "Items" | "Preview" | "Skills" | "Tree",
    (props: WorkspaceProps) => JSX.Element
  >
> = {
  Calcs: ({ build, workbench, calcsStat, onCalcsStatChange }) => (
    <CalcsTab
      key={workbench.buildGeneration}
      build={build}
      tree={workbench.tree}
      buildRevision={workbench.buildRevision}
      getStatBreakdown={workbench.getStatBreakdown}
      inspectCalcs={workbench.inspectCalcs}
      loadGemStates={workbench.getSkillGroupGemStates}
      listMonsters={workbench.listMonsters}
      onSetMonsterLibrary={workbench.edits.handleSetMonsterLibrary}
      onUpdateChoices={workbench.edits.handleUpdateCalcsSkillChoices}
      selectedStat={calcsStat}
      onSelectedStatChange={onCalcsStatChange}
      onSetViewState={workbench.viewState.handleSetViewState}
    />
  ),
  Compare: ({ build, workbench }) => <CompareTab build={build} workbench={workbench} />,
  Items: ({ build, workbench }) => (
    <ItemsTab
      key={workbench.buildGeneration}
      build={build}
      buildRevision={workbench.buildRevision}
      game={workbench.status?.active_game ?? "poe1"}
      loaded={isGameLoaded(workbench)}
      tree={workbench.tree}
      treeTools={workbench}
      edits={workbench.edits}
      availableItemAffixes={workbench.availableItemAffixes}
      sharedItems={workbench}
      listBaseItems={workbench.listBaseItems}
      listRunes={workbench.listRunes}
      listUniques={workbench.listUniques}
      rankAnoints={workbench.rankAnoints}
      listRares={workbench.listRares}
      listViscera={workbench.listViscera}
    />
  ),
  Preview: ({ build, workbench }) => <PreviewTab build={build} workbench={workbench} />,
  Skills: ({ build, workbench }) => (
    <SkillsTab
      key={workbench.buildGeneration}
      assetRevision={workbench.assetRevision}
      build={build}
      game={workbench.status?.active_game ?? "poe1"}
      loaded={isGameLoaded(workbench)}
      edits={workbench.edits}
      listGems={workbench.listGems}
      getGemTooltip={workbench.getGemTooltip}
      getSkillGroupGemStates={workbench.getSkillGroupGemStates}
      previewSkillEdit={workbench.previewSkillEdit}
      getChosenGemLevel={workbench.getChosenGemLevel}
      rankGems={workbench.rankGems}
      buildRevision={workbench.buildRevision}
    />
  ),
  Tree: ({ allocMode, build, onAllocMode, workbench }) => (
    <TreePanel
      build={build}
      workbench={workbench}
      allocMode={allocMode}
      onAllocMode={onAllocMode}
    />
  ),
};

export { PANELS };
