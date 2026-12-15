// Props carry readonly tree spec sets and handlers.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CompareTreeSpecsFn, SpecCompareState } from "./use-spec-compare";
import type { Game, TreeGraphView } from "../../../backend/types";
import type { JSX, ReactNode } from "react";
import { convertBarOf, versionSelectOf } from "../../toolbar/version/tree-version-controls";
import type { LoadSpecTooltip } from "../../toolbar/specs/use-spec-tooltip";
import { ResetTreeControl } from "./ResetTreeControl";
import type { SpecManager } from "../../toolbar/specs/use-spec-manager";
import type { TimelessFinderActions } from "../../../header/modals/timeless/TimelessFinderButton";
import { TimelessFinderButton } from "../../../header/modals/timeless/TimelessFinderButton";
import { TreeSpecBar } from "./TreeSpecBar";
import type { TreeSpecHandlers } from "./TreeSpecBar";
import { TreeSpecManager } from "../../toolbar/specs/TreeSpecManager";
import type { TreeUrlTools } from "../../toolbar/specs/TreeSpecManager";
import type { TreeVersionControls } from "../../toolbar/version/tree-version-controls";

const INITIAL_VERSION = 0;

interface TreeBarControlsProps {
  readonly game: Game;
  readonly hasBuild: boolean;
  readonly tree: TreeGraphView | undefined;
  readonly buildGeneration?: number | undefined;
  readonly buildRevision?: number | undefined;
  /** Tree spec drop-down in the tree bar. Hidden when omitted. */
  readonly specs?: TreeSpecHandlers | undefined;
  readonly exportActiveTreeUrl?: (() => Promise<string>) | undefined;
  readonly onImportTreeUrl?: TreeUrlTools["handleImportUrl"];
  readonly compareTreeSpecs?: CompareTreeSpecsFn | undefined;
  readonly specCompare: SpecCompareState;
  readonly timelessFinder?: TimelessFinderActions | undefined;
  /** Removes every tattoo. Only `PoE` 1 builds have it. */
  readonly onRemoveTattoos?: (() => void) | undefined;
  /** Unallocates all nodes except the class starts. Hidden when omitted. */
  readonly onResetTree?: (() => void) | undefined;
  /** The tree spec manager popup. */
  readonly specManager: SpecManager;
  /** Loads the tooltip of a tree spec. */
  readonly loadSpecTooltip?: LoadSpecTooltip | undefined;
  /** The "Version:" drop-down and the convert bar. Hidden without game data. */
  readonly treeVersions?: TreeVersionControls | undefined;
  /** Opens the "Tree Converted" message after "Convert to X" of the convert bar. */
  readonly onTreeConverted: (label: string) => void;
}

/** The controls of the tree bar in the places of upstream `TreeTab`, around the node search. */
interface TreeBarControls {
  /** The bar above the tree bar while the active spec uses an older tree. */
  readonly convert: ReactNode;
  /** The spec drop-down, "Compare:", the reset button, and "Version:", before the search. */
  readonly specs: ReactNode;
  /** "Find Timeless Jewel", after the search. */
  readonly finder: ReactNode;
}

function compareWhenSupported(props: TreeBarControlsProps): SpecCompareState | undefined {
  if (props.compareTreeSpecs === undefined) {
    return undefined;
  }
  return props.specCompare;
}

function urlToolsOf(props: TreeBarControlsProps): TreeUrlTools | undefined {
  const { exportActiveTreeUrl, onImportTreeUrl } = props;
  if (
    props.game === "poe2" ||
    !props.hasBuild ||
    exportActiveTreeUrl === undefined ||
    onImportTreeUrl === undefined
  ) {
    return undefined;
  }
  return {
    buildRevision: props.buildRevision ?? INITIAL_VERSION,
    handleExportUrl: exportActiveTreeUrl,
    handleImportUrl: onImportTreeUrl,
  };
}

/** The "Manage Passive Trees" popup while it is open. */
function renderSpecManager(props: TreeBarControlsProps): JSX.Element | undefined {
  const { specManager, specs } = props;
  if (!specManager.open || specs === undefined) {
    return undefined;
  }
  return (
    <TreeSpecManager
      specs={specs}
      rows={specManager.rows}
      urlTools={urlToolsOf(props)}
      onClose={specManager.handleClose}
    />
  );
}

/** "Find Timeless Jewel", which upstream `PoE` 2 does not have. */
function renderFinder(props: TreeBarControlsProps, scope: string): JSX.Element | undefined {
  const { game, timelessFinder } = props;
  if (!props.hasBuild || props.tree === undefined || timelessFinder === undefined) {
    return undefined;
  }
  if (game !== "poe1") {
    return undefined;
  }
  return <TimelessFinderButton actions={timelessFinder} buildScope={scope} game={game} />;
}

/** The controls of the tree bar, other than the search and the node power controls. */
function treeBarControls(props: TreeBarControlsProps): TreeBarControls {
  const { hasBuild, onResetTree, specs, tree, treeVersions } = props;
  const scope = `${props.buildGeneration}:${props.buildRevision}`;
  return {
    convert: convertBarOf(treeVersions, props.onTreeConverted),
    // Like upstream, the finder stays open after it adds a jewel; only a new build closes it.
    finder: renderFinder(props, String(props.buildGeneration)),
    specs: (
      <>
        {specs !== undefined && (
          <TreeSpecBar
            specs={specs}
            compare={compareWhenSupported(props)}
            onManageSpecs={props.specManager.handleOpen}
            loadSpecTooltip={props.loadSpecTooltip}
            revision={scope}
          />
        )}
        {hasBuild && tree !== undefined && onResetTree !== undefined && (
          <ResetTreeControl
            key={`${props.buildGeneration}:${specs?.active}`}
            game={props.game}
            onReset={onResetTree}
            onRemoveTattoos={props.onRemoveTattoos}
          />
        )}
        {versionSelectOf(treeVersions)}
        {renderSpecManager(props)}
      </>
    ),
  };
}

export { treeBarControls };
export type { TreeBarControls, TreeBarControlsProps };
