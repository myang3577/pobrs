// Indexes, zero, one, and geometry or format values read clearer as literals.

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { CalcsTab } from "./tabs/CalcsTab";
import type { CalcsTabProps } from "./tabs/CalcsTab";
import { ConfigTab } from "./tabs/config/ConfigTab";
import { ImportTab } from "./tabs/import/ImportTab";
import { ItemsTab } from "./tabs/ItemsTab";
import type { JSX } from "react";
import { NotesTab } from "./tabs/notes/NotesTab";
import { SkillsTab } from "./tabs/SkillsTab";
import { TreePanel } from "./tree/TreePanel";
import type { Workbench } from "./state/use-workbench";
import { WorkspaceProviders } from "./WorkspaceProviders";

/** An imported build. */
type Build = NonNullable<Workbench["build"]>;

type Tab = "Calcs" | "Config" | "Import" | "Items" | "Notes" | "Skills" | "Tree";

interface WorkspaceProps {
  readonly tab: Tab;
  /** The build of the active game. */
  readonly build: Build | undefined;
  /** Stats of the pinned comparison baseline. */
  readonly baseline?: CalcsTabProps["baseline"];
  readonly workbench: Workbench;
  /** Guarded text/code build import handler. */
  readonly onImport: (input: string) => void;
  /** Guarded XML file build import handler. */
  readonly onImportFile: (path: string) => void;
  /** Stat whose breakdown the Calcs tab shows. */
  readonly calcsStat: string | undefined;
  /** Increments when sidebar navigation should reset Calcs back to Main Skill. */
  readonly calcsTargetReset?: number | undefined;
  readonly onCalcsStatChange: (stat?: string) => void;
}

function isGameLoaded({ status }: Workbench): boolean {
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
  Import: ({ build, workbench, onImport, onImportFile }) => (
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
      buildPlanner={workbench}
      plannerDraft={workbench.drafts.buildPlanner}
      onSetPlannerGeneratedItemText={workbench.edits.handleSetBuildPlannerGeneratedItemText}
      onExport={workbench.edits.handleExport}
      onImport={onImport}
      onLoadData={workbench.handleLoadData}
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

/** The panel of the selected tab. */
function Workspace(props: WorkspaceProps): JSX.Element {
  return (
    <WorkspaceProviders build={props.build} queries={props.workbench}>
      {PANELS[props.tab](props)}
    </WorkspaceProviders>
  );
}

export { Workspace };
export type { Tab };
