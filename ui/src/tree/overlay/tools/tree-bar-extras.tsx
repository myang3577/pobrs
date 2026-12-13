// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The Reset Tree control is a small local component of the bar.

import type { CompareTreeSpecsFn, SpecCompareState } from "./use-spec-compare";
import type {
  Game,
  JewelItemView,
  TreeGraphView,
  TreeJewelSocketView,
} from "../../../backend/types";
import type { TreeSpecBarProps, TreeSpecHandlers } from "./TreeSpecBar";
import { ConfirmButton } from "../../../shared/confirm-button/ConfirmButton";
import type { JSX } from "react";
import { JewelSockets } from "./JewelSockets";
import { ResetTreeControl } from "./ResetTreeControl";
import type { SpecManager } from "../../toolbar/specs/use-spec-manager";
import { TreeSpecBar } from "./TreeSpecBar";
import { TreeSpecManager } from "../../toolbar/specs/TreeSpecManager";
import type { TreeUrlTools } from "../../toolbar/specs/TreeSpecManager";

const NO_SOCKETS: readonly TreeJewelSocketView[] = [];
const NO_JEWELS: readonly JewelItemView[] = [];
const DEFAULT_SPEC_INDEX = 1;
const INITIAL_VERSION = 0;

interface TreeBarExtrasProps {
  readonly game: Game;
  readonly hasBuild: boolean;
  readonly tree: TreeGraphView | undefined;
  readonly buildGeneration?: number | undefined;
  readonly buildRevision?: number | undefined;
  /** Tree spec selector in the tree bar. Hidden when omitted. */
  readonly specs?: TreeSpecHandlers | undefined;
  readonly exportActiveTreeUrl?: (() => Promise<string>) | undefined;
  readonly onImportTreeUrl?: TreeSpecBarProps["onImportTreeUrl"];
  readonly compareTreeSpecs?: CompareTreeSpecsFn | undefined;
  readonly specCompare: SpecCompareState;
  readonly timelessFinder?: TreeSpecBarProps["timelessFinder"];
  /** Allocated jewel sockets of the active spec. */
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  readonly jewelItems?: readonly JewelItemView[] | undefined;
  readonly onSetTreeJewel?: ((nodeId: number, itemId: number | null) => void) | undefined;
  /** Removes every tattoo and runegraft. Hidden when omitted. */
  readonly onRemoveTattoos?: (() => void) | undefined;
  /** Unallocates all nodes except the class starts. Hidden when omitted. */
  readonly onResetTree?: (() => void) | undefined;
  /** The tree spec manager popup. */
  readonly specManager: SpecManager;
  /** Loads the tooltip of a tree spec. */
  readonly loadSpecTooltip?: TreeSpecBarProps["loadSpecTooltip"];
}

function finderWhenLoaded(props: TreeBarExtrasProps): TreeSpecBarProps["timelessFinder"] {
  if (props.tree === undefined) {
    return undefined;
  }
  return props.timelessFinder;
}

function compareWhenSupported(props: TreeBarExtrasProps): SpecCompareState | undefined {
  if (props.compareTreeSpecs === undefined) {
    return undefined;
  }
  return props.specCompare;
}

function urlToolsOf(props: TreeBarExtrasProps): TreeUrlTools | undefined {
  const { exportActiveTreeUrl, onImportTreeUrl } = props;
  if (!props.hasBuild || exportActiveTreeUrl === undefined || onImportTreeUrl === undefined) {
    return undefined;
  }
  return {
    buildRevision: props.buildRevision ?? INITIAL_VERSION,
    onExportUrl: exportActiveTreeUrl,
    onImportUrl: onImportTreeUrl,
  };
}

/** The "Manage Passive Trees" popup while it is open. */
function renderSpecManager(props: TreeBarExtrasProps): JSX.Element | undefined {
  const { specManager, specs } = props;
  if (!specManager.open || specs === undefined) {
    return undefined;
  }
  return (
    <TreeSpecManager
      specs={specs}
      rows={specManager.rows}
      loadTooltip={props.loadSpecTooltip}
      revision={`${props.buildGeneration}:${props.buildRevision}`}
      urlTools={urlToolsOf(props)}
      onClose={specManager.handleClose}
    />
  );
}

/** Tree spec, compare, URL, finder, jewel, and reset controls at the start of the tree bar. */
function treeBarExtras(props: TreeBarExtrasProps): JSX.Element {
  const { game, hasBuild, onSetTreeJewel, specs, tree } = props;
  return (
    <>
      <TreeSpecBar
        specs={specs}
        hasBuild={hasBuild}
        buildRevision={props.buildRevision ?? INITIAL_VERSION}
        compare={compareWhenSupported(props)}
        exportActiveTreeUrl={props.exportActiveTreeUrl}
        onImportTreeUrl={props.onImportTreeUrl}
        finderGame={game}
        finderScope={`${props.buildGeneration}:${props.buildRevision}`}
        timelessFinder={finderWhenLoaded(props)}
        onManageSpecs={props.specManager.handleOpen}
        loadSpecTooltip={props.loadSpecTooltip}
      />
      {hasBuild && onSetTreeJewel !== undefined && (
        <JewelSockets
          sockets={props.jewelSockets ?? NO_SOCKETS}
          items={props.jewelItems ?? NO_JEWELS}
          onSetJewel={onSetTreeJewel}
        />
      )}
      {hasBuild && tree !== undefined && props.onResetTree !== undefined && (
        <ResetTreeControl
          key={`${props.buildGeneration ?? INITIAL_VERSION}:${specs?.active ?? DEFAULT_SPEC_INDEX}`}
          onReset={props.onResetTree}
        />
      )}
      {hasBuild && props.onRemoveTattoos !== undefined && (
        <ConfirmButton
          label="Remove All Tattoos"
          confirmLabel="Confirm Remove?"
          confirmAriaLabel="Confirm remove all tattoos"
          hint="Ctrl+Z undoes the removal."
          onConfirm={props.onRemoveTattoos}
        />
      )}
      {renderSpecManager(props)}
    </>
  );
}

export { treeBarExtras };
export type { TreeBarExtrasProps };
