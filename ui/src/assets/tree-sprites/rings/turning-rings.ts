// Sprites hold canvas images, which are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Size, ViewTransform } from "../../../tree/tree-geometry";
import { isOffscreen, project } from "../../../tree/tree-geometry";
import type { JewelRadius } from "../../../tree/draw/radius/jewel-radius";
import type { TreeNodeView } from "../../../backend/types";
import type { TreeSprites } from "../sprite-art";
import { socketRingArt } from "./socket-ring-art";
import { uiImage } from "../sprite-art";

/** What the ring art of the socketed jewels depends on. */
interface TurningRingState {
  readonly sprites?: TreeSprites | undefined;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  readonly jewelRadii: ReadonlyMap<number, JewelRadius>;
  readonly socketJewels?: ReadonlyMap<number, string> | undefined;
  readonly view: ViewTransform;
  readonly size: Size;
}

/** Whether the jewel text draws ring art that turns: conqueror rings or the shaded rings. */
function turns(sprites: TreeSprites, text: string | undefined): boolean {
  const art = socketRingArt(sprites, text);
  return (
    art.kind === "conqueror" ||
    (art.kind === "shaded" && uiImage(sprites, "ShadedOuterRing") !== undefined)
  );
}

/** Whether the canvas shows the turning ring art of a socketed jewel. The tree then animates. */
function hasTurningRings(state: TurningRingState): boolean {
  const { sprites, view } = state;
  if (sprites === undefined) {
    return false;
  }
  for (const [nodeId, radius] of state.jewelRadii) {
    const node = state.nodeById.get(nodeId);
    const visible =
      node !== undefined &&
      !isOffscreen(project(view, node), radius.outer * view.scale, state.size);
    if (visible && turns(sprites, state.socketJewels?.get(nodeId))) {
      return true;
    }
  }
  return false;
}

export { hasTurningRings };
export type { TurningRingState };
