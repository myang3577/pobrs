// Passive header art keys mirror upstream PoB 1 / PoE 2 Tooltip.lua asset names.

import type { GameAssetManifest, TreeNodeKind, TreeNodeView } from "../../../backend/types";
import type { ThreeSliceKeys } from "./item-art";

const PASSIVE_HEADER_HEIGHT = 38;

const KIND_PREFIXES: Readonly<Record<TreeNodeKind, readonly string[]>> = {
  keystone: ["keystonepassiveheader"],
  mastery: ["masteryheaderunallocated", "notablepassiveheader"],
  normal: ["normalpassiveheader"],
  notable: ["notablepassiveheader"],
  socket: ["jewelpassiveheader"],
  start: ["normalpassiveheader"],
};

const ORACLE_KIND_PREFIXES: Readonly<Partial<Record<TreeNodeKind, readonly string[]>>> = {
  keystone: ["oraclekeystonepassiveheader", "keystonepassiveheader"],
  normal: ["oraclenormalpassiveheader", "normalpassiveheader"],
  notable: ["oraclenotablepassiveheader", "notablepassiveheader"],
};

interface PassiveHeaderOptions {
  readonly allocatedMastery?: boolean | undefined;
  /** Selects PoE 2 `oracle*passiveheader*` headers for Oracle-constrained nodes when present. */
  readonly oracle?: boolean | undefined;
}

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

function candidatePrefixes(
  node: TreeNodeView,
  allocatedMastery: boolean,
  oracle: boolean,
): readonly string[] {
  if (node.kind === "mastery" && allocatedMastery) {
    return ["masteryheaderallocated", "masteryheaderunallocated", "notablepassiveheader"];
  }
  if (node.kind !== "mastery" && (node.ascendancy || node.ascendancy_name !== null)) {
    return ["ascendancypassiveheader", "notablepassiveheader"];
  }
  if (oracle) {
    const oraclePrefixes = ORACLE_KIND_PREFIXES[node.kind];
    if (oraclePrefixes !== undefined) {
      return oraclePrefixes;
    }
  }
  return KIND_PREFIXES[node.kind];
}

function normalizeOptions(options: boolean | PassiveHeaderOptions): {
  readonly allocatedMastery: boolean;
  readonly oracle: boolean;
} {
  if (typeof options === "boolean") {
    return { allocatedMastery: options, oracle: false };
  }
  return {
    allocatedMastery: options.allocatedMastery ?? false,
    oracle: options.oracle ?? false,
  };
}

/**
 * Resolves the 3-slice passive tooltip header keys for `node` against `manifest.ui_icons`.
 *
 * Returns `undefined` when `manifest` is absent or no matching header slice set exists.
 */
function resolvePassiveHeaderKeys(
  manifest: GameAssetManifest | undefined,
  node: TreeNodeView,
  options: boolean | PassiveHeaderOptions = false,
): ThreeSliceKeys | undefined {
  const { allocatedMastery, oracle } = normalizeOptions(options);
  for (const prefix of candidatePrefixes(node, allocatedMastery, oracle)) {
    if (hasSliceSet(manifest, prefix)) {
      return makeSliceKeys(prefix);
    }
  }
  return undefined;
}

export { resolvePassiveHeaderKeys };
