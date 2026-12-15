// Tree positions and radii read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { loadedSprites, manifestOf, treeNode } from "../sprite-fixtures";
import { hasTurningRings } from "./turning-rings";

const SOCKET = treeNode(1, { kind: "socket", x: 0 });
const FAR_SOCKET = treeNode(2, { kind: "socket", x: 100_000 });
const SPRITES = loadedSprites(manifestOf("poe1", {}));
const RING = { increased: false, inner: 0, outer: 960 };

function stateOf(socket: number, jewel: string): Parameters<typeof hasTurningRings>[0] {
  return {
    jewelRadii: new Map([[socket, RING]]),
    nodeById: new Map([SOCKET, FAR_SOCKET].map((node) => [node.id, node])),
    size: { height: 600, width: 800 },
    socketJewels: new Map([[socket, jewel]]),
    sprites: SPRITES,
    view: { offsetX: 400, offsetY: 300, scale: 0.1 },
  };
}

describe(hasTurningRings, () => {
  it("is true while the shaded rings of a socketed jewel are on the canvas", () => {
    expect(hasTurningRings(stateOf(SOCKET.id, "Cobalt Jewel"))).toBe(true);
  });

  it("is false for rings off the canvas, without sprites, and for an Abyss timeless jewel", () => {
    expect(hasTurningRings(stateOf(FAR_SOCKET.id, "Cobalt Jewel"))).toBe(false);
    expect(hasTurningRings({ ...stateOf(SOCKET.id, "Cobalt Jewel"), sprites: undefined })).toBe(
      false,
    );
    const abyss = "Heroic Tragedy\nBinding 100 souls to phylacteries to sustain Kurgal";
    expect(hasTurningRings(stateOf(SOCKET.id, abyss))).toBe(false);
  });
});
