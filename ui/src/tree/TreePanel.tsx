// The 1-based default spec reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { nodeChoicesOf, removeTattoosOf } from "./choices/tree-choice-edits";
import { ClassChangeModal } from "../header/character/ClassChangeModal";
import type { JSX } from "react";
import type { TreeNodeView } from "../backend/types";
import { TreeTab } from "./TreeTab";
import type { Workbench } from "../state/use-workbench";
import { useClassChange } from "../header/character/use-class-change";
import { usePlannerNoteEditor } from "../shared/planner-note/use-planner-note";

type Build = NonNullable<Workbench["build"]>;

interface TreePanelProps {
  /** The build of the active game. */
  readonly build: Build | undefined;
  readonly workbench: Workbench;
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

/** Opens the editor of the build planner note of a node. Only `PoE` 2 nodes have one. */
function nodeNoteEditor(
  build: Build | undefined,
  notes: ReturnType<typeof usePlannerNoteEditor>,
): ((node: TreeNodeView) => void) | undefined {
  if (build?.game !== "poe2") {
    return undefined;
  }
  return (node) => {
    notes.edit({ kind: "node", node_id: node.id }, `Note: ${node.name || "Passive"}`);
  };
}

/** The Tree tab of the workbench. */
function TreePanel({ build, workbench }: TreePanelProps): JSX.Element {
  const classChange = useClassChange(build, workbench.edits.handleChangeClass);
  const notes = usePlannerNoteEditor(workbench.edits);
  return (
    <>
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
          handleMove: workbench.edits.handleMoveTreeSpec,
          handleRename: workbench.edits.handleRenameSet,
          handleSelect: workbench.edits.handleSetActiveSpec,
          sets: build?.tree_specs ?? [],
        }}
        allocated={build?.allocated_nodes ?? []}
        allocationCounts={build?.allocation_counts}
        masteryEffects={build?.mastery_effects}
        nodeOverrides={build?.node_overrides}
        nodeChoices={nodeChoicesOf(build, workbench.edits, classChange.request)}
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
        onRemoveTattoos={removeTattoosOf(build, workbench.edits)}
        onEditNodeNote={nodeNoteEditor(build, notes)}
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
      <ClassChangeModal flow={classChange} />
      {notes.element}
    </>
  );
}

export { TreePanel };
