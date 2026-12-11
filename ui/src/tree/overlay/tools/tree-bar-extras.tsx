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
import { ConfirmButton } from "../../../shared/ConfirmButton";
import type { JSX } from "react";
import { JewelSockets } from "./JewelSockets";
import { ResetTreeControl } from "./ResetTreeControl";
import { TreeSpecBar } from "./TreeSpecBar";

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
    </>
  );
}

export { treeBarExtras };
export type { TreeBarExtrasProps };
