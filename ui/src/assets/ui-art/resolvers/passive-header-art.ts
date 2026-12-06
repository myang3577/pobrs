// Passive header art keys mirror upstream PoB 1 / PoE 2 tooltip asset names.

import type { GameAssetManifest, TreeNodeKind, TreeNodeView } from "../../../backend/types";
import type { ThreeSliceKeys } from "./item-art";

const PASSIVE_HEADER_HEIGHT = 36;

const KIND_PREFIXES: Readonly<Record<TreeNodeKind, readonly string[]>> = {
  keystone: ["keystonepassiveheader"],
  mastery: ["masteryheaderunallocated", "notablepassiveheader"],
  normal: ["normalpassiveheader"],
  notable: ["notablepassiveheader"],
  socket: ["jewelpassiveheader"],
  start: ["normalpassiveheader"],
};

function makeSliceKeys(prefix: string): ThreeSliceKeys {
  return {
    height: PASSIVE_HEADER_HEIGHT,
    left: `${prefix}left`,
    middle: `${prefix}middle`,
    right: `${prefix}right`,
  };
}

function hasSliceSet(manifest: GameAssetManifest | undefined, prefix: string): boolean {
  if (manifest === undefined) {
    return false;
  }
  return (
    manifest.ui_icons[`${prefix}left`] !== undefined &&
    manifest.ui_icons[`${prefix}middle`] !== undefined &&
    manifest.ui_icons[`${prefix}right`] !== undefined
  );
}

function candidatePrefixes(node: TreeNodeView, allocatedMastery: boolean): readonly string[] {
  if (node.kind === "mastery" && allocatedMastery) {
    return ["masteryheaderallocated", "masteryheaderunallocated", "notablepassiveheader"];
  }
  if (node.kind !== "mastery" && (node.ascendancy || node.ascendancy_name !== null)) {
    return ["ascendancypassiveheader", "notablepassiveheader"];
  }
  return KIND_PREFIXES[node.kind];
}

/**
 * Resolves the 3-slice passive tooltip header keys for `node` against `manifest.ui_icons`.
 *
 * Returns `undefined` when `manifest` is absent or no matching header slice set exists.
 */
function resolvePassiveHeaderKeys(
  manifest: GameAssetManifest | undefined,
  node: TreeNodeView,
  allocatedMastery = false,
): ThreeSliceKeys | undefined {
  for (const prefix of candidatePrefixes(node, allocatedMastery)) {
    if (hasSliceSet(manifest, prefix)) {
      return makeSliceKeys(prefix);
    }
  }
  return undefined;
}

export { resolvePassiveHeaderKeys };
