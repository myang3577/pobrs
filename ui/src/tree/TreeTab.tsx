// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, eslint/no-ternary */

// The Reset Tree control is a small local component of the tab.
/* oxlint-disable react/no-multi-comp */

import type {
  BuildView,
  ClusterGraphView,
  GameAssetManifest,
  JewelItemView,
  NamedSetSummary,
  TreeGraphView,
  TreeJewelSocketView,
} from "../backend/types";
import { TreeArtContext, useJewelRadii, useTreeArt } from "../assets/tree-sprites/tree-art";
import type { TreeSpecBarProps, TreeSpecHandlers } from "./overlay/tools/TreeSpecBar";
import { clusterSocketIds, mergeClusterGraph } from "./path/merge-cluster-graph";
import type { CompareTreeSpecsFn } from "./overlay/tools/use-spec-compare";
import { ConfirmButton } from "../shared/ConfirmButton";
import type { JSX } from "react";
import { JewelSockets } from "./JewelSockets";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeCanvasProps } from "./TreeCanvas";
import { TreeSpecBar } from "./overlay/tools/TreeSpecBar";
import { indexAnnotations } from "./draw/annotations";
import { useMemo } from "react";
import { useSpecCompare } from "./overlay/tools/use-spec-compare";

const NO_SOCKETS: readonly TreeJewelSocketView[] = [];
const NO_JEWELS: readonly JewelItemView[] = [];
const NO_SPECS: readonly NamedSetSummary[] = [];
const DEFAULT_SPEC_INDEX = 1;
const INITIAL_VERSION = 0;

interface TreeTabProps extends Omit<
  TreeCanvasProps,
  "annotations" | "clusterSockets" | "tree" | "jewelRadii" | "specCompare"
> {
  readonly tree: TreeGraphView | undefined;
  /**
   * Item and jewel annotations of the active tree. Absent when the engine did not evaluate the
   * build: the jewel rings then come from the jewel text.
   */
  readonly treeAnnotations?: BuildView["tree_annotations"] | undefined;
  /** Positioned cluster jewel nodes and edges for the active `PoE` 1 build. */
  readonly clusterGraph?: ClusterGraphView | undefined;
  /** Allocated jewel sockets of the active spec. */
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  readonly jewelItems?: readonly JewelItemView[] | undefined;
  readonly onSetTreeJewel?: ((nodeId: number, itemId: number | null) => void) | undefined;
  /** Tree spec selector in the tree bar. Hidden when omitted. */
  readonly specs?: TreeSpecHandlers | undefined;
  readonly exportActiveTreeUrl?: (() => Promise<string>) | undefined;
  readonly onImportTreeUrl?: ((url: string) => Promise<string | undefined>) | undefined;
  readonly compareTreeSpecs?: CompareTreeSpecsFn | undefined;
  readonly timelessFinder?: TreeSpecBarProps["timelessFinder"];
  /** The visual assets of the game. Nodes draw as sprites with it, as plain shapes without. */
  readonly assetManifest?: GameAssetManifest | undefined;
  /** Increments on data reload so sheet URLs and caches refresh. */
  readonly assetRevision?: number | undefined;
  /** Active build base class name (used to select `PoE` 2 class wheel art). */
  readonly className?: string | null | undefined;
  /** Active build ascendancy name (used to select `PoE` 2 ascendancy center art). */
  readonly ascendancyName?: string | null | undefined;
  /** Unallocates all nodes except the class starts. Hidden when omitted. */
  readonly onResetTree?: (() => void) | undefined;
}

/** The Reset Tree button with its inline confirm step. Undo restores the tree. */
function ResetTreeControl({ onReset }: { readonly onReset: () => void }): JSX.Element {
  return (
    <div className="tree-reset">
      <ConfirmButton
        label="Reset Tree"
        confirmLabel="Confirm Reset?"
        confirmAriaLabel="Confirm reset tree"
        hint="Ctrl+Z undoes the reset."
        onConfirm={onReset}
      />
    </div>
  );
}

function compareWhenSupported(
  compareTreeSpecs: CompareTreeSpecsFn | undefined,
  state: ReturnType<typeof useSpecCompare>,
): ReturnType<typeof useSpecCompare> | undefined {
  if (compareTreeSpecs === undefined) {
    return undefined;
  }
  return state;
}

interface TreeTabView {
  readonly annotations: ReturnType<typeof indexAnnotations>;
  readonly art: ReturnType<typeof useTreeArt>;
  readonly clusterSockets: ReturnType<typeof clusterSocketIds>;
  readonly jewelItems: readonly JewelItemView[];
  readonly jewelRadii: ReturnType<typeof useJewelRadii>;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly mergedTree: TreeGraphView | undefined;
  readonly specCompare: ReturnType<typeof useSpecCompare>;
}

function useTreeTabView(props: TreeTabProps): TreeTabView {
  const { clusterGraph, compareTreeSpecs, game, specs, tree, treeAnnotations } = props;
  const jewelSockets = props.jewelSockets ?? NO_SOCKETS;
  const jewelItems = props.jewelItems ?? NO_JEWELS;
  const clusterSockets = useMemo(() => clusterSocketIds(clusterGraph), [clusterGraph]);
  const jewelRadii = useJewelRadii(
    game,
    { clusterSockets, items: jewelItems, sockets: jewelSockets },
    treeAnnotations?.jewel_radii,
  );
  const annotations = useMemo(() => indexAnnotations(treeAnnotations), [treeAnnotations]);
  const art = useTreeArt({
    ascendancyName: props.ascendancyName,
    assetRevision: props.assetRevision,
    className: props.className,
    items: jewelItems,
    manifest: props.assetManifest,
    sockets: jewelSockets,
  });
  const mergedTree = useMemo((): TreeGraphView | undefined => {
    if (tree === undefined) {
      return undefined;
    }
    return mergeClusterGraph(tree, clusterGraph);
  }, [tree, clusterGraph]);
  const specCompare = useSpecCompare({
    activeSpec: specs?.active ?? DEFAULT_SPEC_INDEX,
    buildGeneration: props.buildGeneration ?? INITIAL_VERSION,
    buildRevision: props.buildRevision ?? INITIAL_VERSION,
    compareTreeSpecs,
    sets: specs?.sets ?? NO_SPECS,
    tree: mergedTree,
  });
  return {
    annotations,
    art,
    clusterSockets,
    jewelItems,
    jewelRadii,
    jewelSockets,
    mergedTree,
    specCompare,
  };
}

/** Tree spec, compare, URL, finder, jewel, and reset controls at the start of the tree bar. */
function treeBarExtras(props: TreeTabProps, view: TreeTabView): JSX.Element {
  const { compareTreeSpecs, game, hasBuild, onSetTreeJewel, specs, tree } = props;
  return (
    <>
      <TreeSpecBar
        specs={specs}
        hasBuild={hasBuild}
        buildRevision={props.buildRevision ?? INITIAL_VERSION}
        compare={compareWhenSupported(compareTreeSpecs, view.specCompare)}
        exportActiveTreeUrl={props.exportActiveTreeUrl}
        onImportTreeUrl={props.onImportTreeUrl}
        finderGame={game}
        finderScope={`${props.buildGeneration}:${props.buildRevision}`}
        timelessFinder={tree === undefined ? undefined : props.timelessFinder}
      />
      {hasBuild && onSetTreeJewel !== undefined && (
        <JewelSockets
          sockets={view.jewelSockets}
          items={view.jewelItems}
          onSetJewel={onSetTreeJewel}
        />
      )}
      {hasBuild && tree !== undefined && props.onResetTree !== undefined && (
        <ResetTreeControl
          key={`${props.buildGeneration ?? INITIAL_VERSION}:${specs?.active ?? DEFAULT_SPEC_INDEX}`}
          onReset={props.onResetTree}
        />
      )}
    </>
  );
}

/**
 * Interactive passive tree. It fills the tab above one bar of controls, like upstream
 * `TreeTab.lua`. A click allocates the path to a node, or unallocates a node.
 */
function TreeTab(props: TreeTabProps): JSX.Element {
  const { game, hasBuild, onSetTreeJewel, tree } = props;
  const view = useTreeTabView(props);
  const extras = treeBarExtras(props, view);
  if (tree === undefined || view.mergedTree === undefined) {
    return (
      <section aria-label="Tree" className="tab-panel tree-panel">
        <div className="tree-tab">
          <p className="muted tree-stage tree-empty">
            Load game data for the active game (Import/Export tab) to view its passive tree.
          </p>
          <div className="tree-toolbar">{extras}</div>
        </div>
      </section>
    );
  }
  return (
    <section aria-label="Tree" className="tab-panel tree-panel">
      <TreeArtContext value={view.art}>
        <TreeCanvas
          key={`${tree.version}:${tree.nodes.length}`}
          tree={view.mergedTree}
          allocated={props.allocated}
          allocationCounts={props.allocationCounts}
          masteryEffects={props.masteryEffects}
          game={game}
          jewelSockets={view.jewelSockets}
          jewelItems={view.jewelItems}
          jewelRadii={view.jewelRadii}
          clusterSockets={view.clusterSockets}
          annotations={view.annotations}
          weaponSet1Nodes={props.weaponSet1Nodes}
          weaponSet2Nodes={props.weaponSet2Nodes}
          hasBuild={hasBuild}
          buildGeneration={props.buildGeneration}
          buildRevision={props.buildRevision}
          onToggleNode={props.onToggleNode}
          onAllocatePath={props.onAllocatePath}
          onSetMasteryEffect={props.onSetMasteryEffect}
          previewMasteryEffect={props.previewMasteryEffect}
          onSetTreeJewel={onSetTreeJewel}
          onPreviewNode={props.onPreviewNode}
          onPreviewPath={props.onPreviewPath}
          computeNodePower={props.computeNodePower}
          specCompare={view.specCompare.overlay}
          toolbarExtras={extras}
        />
      </TreeArtContext>
    </section>
  );
}

export { TreeTab };
