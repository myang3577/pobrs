// Edge helpers take the state, both edge ends, and the join flag.
/* oxlint-disable eslint/max-params */

// Canvas contexts, maps, and sets are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NO_WEAPON_SETS, edgeWeaponSet } from "../../../tree/draw/weapon-sets";
import type { Size, ViewTransform } from "../../../tree/tree-geometry";
import type { TreeGraphView, TreeNodeView } from "../../../backend/types";
import type { ConnectorTintState } from "./connector-tint";
import type { SpecCompareOverlay } from "../../../tree/draw/refund";
import type { TreeSprites } from "../sprite-art";
import type { WeaponSetNodes } from "../../../tree/draw/weapon-sets";

/** The slice of tree draw state needed to render edges and connectors. */
interface EdgeDrawState extends ConnectorTintState {
  readonly graph: TreeGraphView;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly allocated: ReadonlySet<number>;
  /** The nodes whose unlock constraint is unmet. Upstream does not draw them. */
  readonly locked?: ReadonlySet<number> | undefined;
  readonly path: ReadonlySet<number>;
  readonly pathStart: number | undefined;
  readonly refund?: ReadonlySet<number> | undefined;
  readonly specCompare?: SpecCompareOverlay | undefined;
  readonly weaponSets?: WeaponSetNodes | undefined;
  readonly sprites?: TreeSprites | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

/** The edge that joins the path to the allocated nodes. Other edges of the start do not count. */
function joinsPathStart(state: EdgeDrawState, from: number, to: number): boolean {
  const { allocated, pathStart } = state;
  return (
    pathStart !== undefined &&
    ((from === pathStart && allocated.has(to)) || (to === pathStart && allocated.has(from)))
  );
}

function isCompareEdge(compare: SpecCompareOverlay | undefined, from: number, to: number): boolean {
  if (compare === undefined) {
    return false;
  }
  return (
    compare.addedNodes.has(from) ||
    compare.addedNodes.has(to) ||
    compare.removedNodes.has(from) ||
    compare.removedNodes.has(to)
  );
}

function isRefundEdge(state: EdgeDrawState, from: number, to: number): boolean {
  const { allocated, refund } = state;
  return (
    refund !== undefined &&
    allocated.has(from) &&
    allocated.has(to) &&
    (refund.has(from) || refund.has(to))
  );
}

type OverlayKind = "preview" | "set1" | "set2" | "set3" | undefined;

function overlayKind(state: EdgeDrawState, from: number, to: number, joined: boolean): OverlayKind {
  if (
    (state.path.has(from) && state.path.has(to)) ||
    (!joined && joinsPathStart(state, from, to))
  ) {
    return "preview";
  }
  if (state.allocated.has(from) && state.allocated.has(to)) {
    const set = edgeWeaponSet(state.weaponSets ?? NO_WEAPON_SETS, from, to);
    if (set !== undefined) {
      return `set${set}`;
    }
  }
  return undefined;
}

/** Whether the edge draws as a plain stroke instead of a connector sprite. */
function mustStrokeEdge(state: EdgeDrawState, fromId: number, toId: number): boolean {
  return (
    state.sprites === undefined ||
    isRefundEdge(state, fromId, toId) ||
    isCompareEdge(state.specCompare, fromId, toId)
  );
}

export { joinsPathStart, mustStrokeEdge, overlayKind };
export type { EdgeDrawState };
