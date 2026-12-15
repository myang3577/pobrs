// The tree spec list, the spec tooltip, the preview of one node alone, and the conversion of
// Tree specs to another tree version.

import type { BuildView, NodeDiffPreview, StatDelta } from "../index";
import type { AllocMode } from "./index";

/** One row of the tree spec list. It needs no calculation. */
interface TreeSpecRow {
  /** 1-based position of the spec. */
  readonly id: number;
  /** Spec title. A spec without one is `Default`, as upstream shows it. */
  readonly title: string;
  readonly class_name: string;
  /** `null` when the spec has no ascendancy. */
  readonly ascendancy_name: string | null;
  /** Allocated passive points, without ascendancy and start nodes. */
  readonly points_used: number;
  /** Display of the tree version, for example `3.28`. */
  readonly version: string;
  /** Whether the spec uses the target tree. Upstream prefixes others with `[version] `. */
  readonly version_is_latest: boolean;
}

/** The gold and nodes that a switch to a spec of the same class refunds. */
interface SpecRefund {
  /** Gold at the character level of the build. */
  readonly gold: number;
  readonly passive_nodes: number;
  readonly ascendancy_nodes: number;
}

/** What a switch from the active spec to another spec changes. */
interface SpecSwitch {
  /** Stat changes of the build with the other spec active. */
  readonly deltas: readonly StatDelta[];
  /** `null` for another class or when no node refunds. */
  readonly refund: SpecRefund | null;
}

/** Tooltip of a tree spec in the spec selector (upstream `TreeTab` `specSelect.tooltipFunc`). */
interface TreeSpecTooltip {
  readonly row: TreeSpecRow;
  /** Allocated jewel sockets, cluster jewel sockets included. */
  readonly jewel_sockets: number;
  /** `null` for the active spec. */
  readonly switch: SpecSwitch | null;
}

/** Commands of the tree spec list and the node tooltip. */
interface TreeSpecCommands {
  /** Rows of the tree specs of the active build, in order. */
  listTreeSpecRows: () => Promise<readonly TreeSpecRow[]>;
  /** Tooltip of the spec at the 1-based `specIndex`. */
  getTreeSpecTooltip: (specIndex: number) => Promise<TreeSpecTooltip>;
  /**
   * The stat change of only this node: allocating it without its path, or unallocating it while
   * its dependent nodes stay.
   */
  previewNodeAlone: (nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>;
  /**
   * Converts the active spec to the tree `version` (upstream `TreeTab:ConvertToVersion`). The
   * converted spec goes after the active spec and becomes active; with `keepOriginal` false it
   * replaces the active spec.
   */
  convertTreeSpec: (version: string, keepOriginal: boolean) => Promise<BuildView>;
  /** Converts each spec of another tree version to `version`. */
  convertAllTreeSpecs: (version: string) => Promise<BuildView>;
}

export type { SpecRefund, SpecSwitch, TreeSpecCommands, TreeSpecRow, TreeSpecTooltip };
