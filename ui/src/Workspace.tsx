// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { CalcsTab } from "./tabs/CalcsTab";
import type { CalcsTabProps } from "./tabs/CalcsTab";
import { ConfigTab } from "./tabs/config/ConfigTab";
import { DiffVisibilityProvider } from "./shared/DiffVisibilityContext";
import { ImportTab } from "./tabs/import/ImportTab";
import { ItemsTab } from "./tabs/ItemsTab";
import type { JSX } from "react";
import { NotesTab } from "./tabs/notes/NotesTab";
import { SkillsTab } from "./tabs/SkillsTab";
import { TreeTab } from "./tree/TreeTab";
import type { Workbench } from "./state/use-workbench";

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

/**
 * The tree annotations of a build that the engine evaluated. Without them, the tree draws jewel
 * rings from the jewel text.
 */
function evaluatedTreeAnnotations(build: Build | undefined): Build["tree_annotations"] | undefined {
  if (build?.evaluated !== true) {
    return undefined;
  }
  return build.tree_annotations;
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
      listBaseItems={workbench.listBaseItems}
      listRunes={workbench.listRunes}
      listUniques={workbench.listUniques}
      rankAnoints={workbench.rankAnoints}
      rankUniquesForSlot={workbench.rankUniquesForSlot}
    />
  ),
  Notes: ({ build, workbench }) => (
    <NotesTab
      key={workbench.buildGeneration}
      build={build}
      edits={workbench.edits}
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
      rankSupportGems={workbench.rankSupportGems}
      buildRevision={workbench.buildRevision}
    />
  ),
  Tree: ({ build, workbench }) => (
    <TreeTab
      tree={workbench.tree}
      assetManifest={workbench.assetManifest}
      assetRevision={workbench.assetRevision}
      className={build?.class_name}
      ascendancyName={build?.ascend_class_name}
      clusterGraph={build?.cluster_graph}
      game={workbench.status?.active_game ?? "poe1"}
      specs={{
        active: build?.active_spec ?? 1,
        handleCreate: workbench.edits.handleCreateSet,
        handleDelete: workbench.edits.handleDeleteSet,
        handleDuplicate: workbench.edits.handleDuplicateSet,
        handleRename: workbench.edits.handleRenameSet,
        handleSelect: workbench.edits.handleSetActiveSpec,
        sets: build?.tree_specs ?? [],
      }}
      allocated={build?.allocated_nodes ?? []}
      allocationCounts={build?.allocation_counts}
      masteryEffects={build?.mastery_effects}
      weaponSet1Nodes={build?.weapon_set1_nodes}
      weaponSet2Nodes={build?.weapon_set2_nodes}
      jewelSockets={build?.jewel_sockets}
      jewelItems={build?.jewel_items}
      treeAnnotations={evaluatedTreeAnnotations(build)}
      onSetTreeJewel={(nodeId, itemId) => {
        void workbench.edits.handleSetTreeJewel(nodeId, itemId);
      }}
      onResetTree={() => {
        void workbench.edits.handleResetTree();
      }}
      hasBuild={build !== undefined}
      buildGeneration={workbench.buildGeneration}
      buildRevision={workbench.buildRevision}
      onToggleNode={workbench.edits.handleToggleNode}
      onAllocatePath={workbench.edits.handleAllocateNodes}
      onSetMasteryEffect={(nodeId, effectId) => {
        void workbench.edits.handleSetMasteryEffect(nodeId, effectId);
      }}
      previewMasteryEffect={workbench.previewMasteryEffect}
      onPreviewNode={workbench.edits.handlePreviewNode}
      onPreviewPath={workbench.edits.handlePreviewNodes}
      computeNodePower={workbench.computeNodePower}
      exportActiveTreeUrl={workbench.exportActiveTreeUrl}
      onImportTreeUrl={workbench.edits.handleImportTreeUrl}
      compareTreeSpecs={workbench.compareTreeSpecs}
      timelessFinder={{
        findTimelessSeeds: workbench.findTimelessSeeds,
        onApply: workbench.edits.handleApplyTimelessSeed,
        timelessFinderCatalog: workbench.timelessFinderCatalog,
      }}
    />
  ),
};

/** The panel of the selected tab. Ctrl or Cmd+D hides the stat diffs of its hover previews. */
function Workspace(props: WorkspaceProps): JSX.Element {
  return <DiffVisibilityProvider>{PANELS[props.tab](props)}</DiffVisibilityProvider>;
}

export { Workspace };
export type { Tab };
