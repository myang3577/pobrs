// The 1-based default spec reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { nodeChoicesOf, removeTattoosOf } from "./choices/tree-choice-edits";
import type { AllocMode } from "../backend/types";
import { ClassChangeModal } from "../header/character/ClassChangeModal";
import { GemTooltipProvider } from "../assets/ui-art/gem-tooltip/GemTooltipProvider";
import type { JSX } from "react";
import { TreeTab } from "./TreeTab";
import type { TreeTabProps } from "./TreeTab";
import type { TreeVersionControls } from "./toolbar/version/tree-version-controls";
import type { Workbench } from "../state/use-workbench";
import { useClassChange } from "../header/character/use-class-change";

type Build = NonNullable<Workbench["build"]>;

interface TreePanelProps {
  /** The build of the active game. */
  readonly build: Build | undefined;
  readonly workbench: Workbench;
  /** What a compared build of the Compare tab changes. */
  readonly compareDiff?: TreeTabProps["compareDiff"];
  /** The jewels of the compared build. Socket tooltips show them. */
  readonly comparedJewels?: TreeTabProps["comparedJewels"];
  /** Controlled passive allocation mode (`PoE` 2 weapon sets). */
  readonly allocMode?: AllocMode | undefined;
  readonly onAllocMode?: ((mode: AllocMode) => void) | undefined;
  /** Search-only footer for Compare Tree (`CompareTab.lua:763-920`). */
  readonly searchOnlyToolbar?: boolean | undefined;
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

/** The tree version drop-down and the convert bar. Absent without game data. */
function treeVersionControls(
  build: Build | undefined,
  edits: Workbench["edits"],
): TreeVersionControls | undefined {
  if (build === undefined || build.tree_versions === null) {
    return undefined;
  }
  return {
    handleConvert: edits.handleConvertTreeSpec,
    handleConvertAll: (version) => {
      void edits.handleConvertAllTreeSpecs(version);
    },
    versions: build.tree_versions,
  };
}

/** The Tree tab of the workbench. */
function TreePanel({
  allocMode,
  build,
  workbench,
  compareDiff,
  comparedJewels,
  onAllocMode,
  searchOnlyToolbar,
}: TreePanelProps): JSX.Element {
  const classChange = useClassChange(build, workbench.edits.handleChangeClass);
  return (
    <GemTooltipProvider getGemTooltip={workbench.getGemTooltip} revision={workbench.assetRevision}>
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
          handleMove: workbench.edits.handleMoveSet,
          handleRename: workbench.edits.handleRenameSet,
          handleSelect: workbench.edits.handleSetActiveSpec,
          sets: build?.tree_specs ?? [],
        }}
        allocated={build?.allocated_nodes ?? []}
        allocationCounts={build?.allocation_counts}
        masteryEffects={build?.mastery_effects}
        nodeOverrides={build?.node_overrides}
        nodeChoices={nodeChoicesOf(build, workbench.edits, classChange.request)}
        weaponSetNodes={build?.weapon_set_nodes}
        weaponSetCount={build?.weapon_set_count}
        allocMode={allocMode}
        onAllocMode={onAllocMode}
        jewelSockets={build?.jewel_sockets}
        jewelItems={build?.jewel_items}
        treeAnnotations={evaluatedTreeAnnotations(build)}
        onSetTreeJewel={(nodeId, itemId) => {
          void workbench.edits.handleSetTreeJewel(nodeId, itemId);
        }}
        onResetTree={() => {
          void workbench.edits.handleResetTree();
        }}
        onRemoveTattoos={removeTattoosOf(build, workbench.edits)}
        treeVersions={treeVersionControls(build, workbench.edits)}
        hasBuild={build !== undefined}
        savedView={
          build && {
            onChange: workbench.viewState.handleSetViewState,
            state: build.view_state.tree_view,
          }
        }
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
        previewNodeAlone={workbench.previewNodeAlone}
        listTreeSpecRows={workbench.listTreeSpecRows}
        loadSpecTooltip={workbench.getTreeSpecTooltip}
        computeNodePower={workbench.computeNodePower}
        exportActiveTreeUrl={workbench.exportActiveTreeUrl}
        onImportTreeUrl={workbench.edits.handleImportTreeUrl}
        compareTreeSpecs={workbench.compareTreeSpecs}
        compareDiff={compareDiff}
        comparedJewels={comparedJewels}
        searchOnlyToolbar={searchOnlyToolbar}
        timelessFinder={
          build && {
            findTimelessSeeds: workbench.findTimelessSeeds,
            onApply: workbench.edits.handleApplyTimelessSeed,
            onSave: (state) => {
              void workbench.viewState.handleSetViewState({ kind: "timeless_finder", ...state });
            },
            saved: build.view_state.timeless,
            timelessFallbackWeights: workbench.timelessFallbackWeights,
            timelessFinderCatalog: workbench.timelessFinderCatalog,
          }
        }
      />
      <ClassChangeModal flow={classChange} />
    </GemTooltipProvider>
  );
}

export { TreePanel };
