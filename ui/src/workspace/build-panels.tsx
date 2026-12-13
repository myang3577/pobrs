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
  Calcs: ({ build, baseline, workbench, calcsStat, calcsTargetReset, onCalcsStatChange }) => (
    <CalcsTab
      key={workbench.buildGeneration}
      build={build}
      baseline={baseline}
      buildRevision={workbench.buildRevision}
      getStatBreakdown={workbench.getStatBreakdown}
      inspectCalcs={workbench.inspectCalcs}
      onUpdateChoices={workbench.edits.handleUpdateCalcsSkillChoices}
      selectedStat={calcsStat}
      targetResetCount={calcsTargetReset}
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
      edits={workbench.edits}
      availableItemAffixes={workbench.availableItemAffixes}
      clusterJewelCatalog={workbench.clusterJewelCatalog}
      clusterJewelAffixes={workbench.clusterJewelAffixes}
      sharedItems={workbench}
      listBaseItems={workbench.listBaseItems}
      listRunes={workbench.listRunes}
      listUniques={workbench.listUniques}
      rankAnoints={workbench.rankAnoints}
      listRares={workbench.listRares}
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
      rankGems={workbench.rankGems}
      buildRevision={workbench.buildRevision}
    />
  ),
  Tree: ({ build, workbench }) => <TreePanel build={build} workbench={workbench} />,
};

export { PANELS };
