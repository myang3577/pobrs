// Indexes, zero, one, and geometry or format values read clearer as literals.

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type { Tab, WorkspaceProps } from "./workspace-props";
import { CalcsTab } from "../tabs/CalcsTab";
import { CompareTab } from "../tabs/compare/CompareTab";
import { ConfigTab } from "../tabs/config/ConfigTab";
import { ImportTab } from "../tabs/import/ImportTab";
import { ItemsTab } from "../tabs/ItemsTab";
import type { JSX } from "react";
import { NotesTab } from "../tabs/notes/NotesTab";
import { SkillsTab } from "../tabs/SkillsTab";
import { TreePanel } from "../tree/TreePanel";

function isGameLoaded({ status }: WorkspaceProps["workbench"]): boolean {
  return status !== undefined && status.loaded_games.includes(status.active_game);
}

const PANELS: Readonly<Record<Tab, (props: WorkspaceProps) => JSX.Element>> = {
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
    />
  ),
  Compare: ({ build, workbench }) => <CompareTab build={build} workbench={workbench} />,
  Config: ({ build, workbench }) => (
    <ConfigTab
      key={workbench.buildGeneration}
      build={build}
      game={workbench.status?.active_game ?? "poe1"}
      loaded={isGameLoaded(workbench)}
      edits={workbench.edits}
      buildGeneration={workbench.buildGeneration}
      drafts={workbench.drafts}
      listConfigOptions={workbench.listConfigOptions}
    />
  ),
  Import: ({
    build,
    workbench,
    onImport,
    onCompareImport,
    onImportFile,
    focusImport,
    onImportFocused,
  }) => (
    <ImportTab
      status={workbench.status}
      build={build}
      buildGeneration={workbench.buildGeneration}
      error={workbench.error}
      notice={workbench.notice}
      exported={workbench.edits.exported}
      files={{
        onExportFile: workbench.handleExportFile,
        onImportFile,
        onPickPath: workbench.pickPath,
      }}
      links={workbench}
      onExport={workbench.edits.handleExport}
      onImport={onImport}
      onCompare={onCompareImport}
      onLoadData={workbench.handleLoadData}
      focusImport={focusImport}
      onImportFocused={onImportFocused}
    />
  ),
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
  Notes: ({ build, workbench }) => (
    <NotesTab
      key={workbench.buildGeneration}
      notes={build?.notes}
      onSave={workbench.edits.handleSaveNotes}
      buildGeneration={workbench.buildGeneration}
      drafts={workbench.drafts}
    />
  ),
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
      rankGems={workbench.rankGems}
      buildRevision={workbench.buildRevision}
    />
  ),
  Tree: ({ build, workbench }) => <TreePanel build={build} workbench={workbench} />,
};

export { PANELS };
