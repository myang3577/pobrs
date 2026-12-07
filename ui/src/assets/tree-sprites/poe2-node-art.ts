// Upstream sprite keys and target sizes read clearer as literals.

// A ternary picks one of two upstream sprite keys more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

import type { FrameState, NodeArt, NodeArtInput } from "./node-art";
import type {
  GameAssetManifest,
  SpriteRect,
  TreeNodeKind,
  TreeNodeView,
} from "../../backend/types";
import { containsWholePhrase, frameSuffix, itemHeaderLines, refIn, sized } from "./node-art";
import type { SpriteRef } from "./sprite-art";

/** The frames of `PoE` 2 are in the `groupBackground` atlas, as upstream `tree.lua` has them. */
const FRAME_CATEGORY = "groupBackground";

/** Upstream `GetNodeTargetSize` icon and frame half sizes, in tree units. */
interface TargetSize {
  readonly icon: number;
  readonly frame: number;
}

const TARGET_SIZES: Readonly<Record<TreeNodeKind, TargetSize>> = {
  keystone: { frame: 120, icon: 82 },
  mastery: { frame: 80, icon: 54 },
  normal: { frame: 54, icon: 37 },
  notable: { frame: 80, icon: 54 },
  socket: { frame: 76, icon: 76 },
  start: { frame: 50, icon: 37 },
};

const ASCENDANCY_SIZES: Readonly<Record<"normal" | "notable", TargetSize>> = {
  normal: { frame: 80, icon: 37 },
  notable: { frame: 100, icon: 54 },
};

/** Half size of the art behind an allocated notable or mastery. */
const EFFECT_RADIUS = 380;

function targetSize(node: TreeNodeView): TargetSize {
  if (node.ascendancy_name !== null && (node.kind === "normal" || node.kind === "notable")) {
    return ASCENDANCY_SIZES[node.kind];
  }
  return TARGET_SIZES[node.kind];
}

const sortedSocketKeysCache = new WeakMap<
  Readonly<Record<string, SpriteRect>>,
  readonly string[]
>();

function sortedSocketKeys(sockets: Readonly<Record<string, SpriteRect>>): readonly string[] {
  let cached = sortedSocketKeysCache.get(sockets);
  if (cached === undefined) {
    cached = Object.keys(sockets).toSorted((left, right) => right.length - left.length);
    sortedSocketKeysCache.set(sockets, cached);
  }
  return cached;
}

/**
 * The `jewelSockets` key of the jewel in `text`: checks exact unique/base header lines first, then
 * matches base-type names inside title lines (longest key first, for example `Time-Lost Sapphire`
 * before `Sapphire`).
 */
function poe2JewelSocket(manifest: GameAssetManifest, text: string): string | undefined {
  const sockets = manifest.tree_sprites["jewelSockets"];
  if (sockets === undefined) {
    return undefined;
  }
  const lines = itemHeaderLines(text);
  const exact = lines.find((line) => sockets[line] !== undefined);
  if (exact !== undefined) {
    return exact;
  }
  return sortedSocketKeys(sockets).find((key) =>
    lines.some((line) => containsWholePhrase(line, key)),
  );
}

const GENERIC_FRAMES: Readonly<Partial<Record<TreeNodeKind, (state: FrameState) => string>>> = {
  keystone: (state) => `KeystoneFrame${frameSuffix(state, "Unallocated")}`,
  normal: (state) => `PSSkillFrame${{ alloc: "Active", path: "Highlighted", unalloc: "" }[state]}`,
  notable: (state) => `NotableFrame${frameSuffix(state, "Unallocated")}`,
  socket: (state) => `JewelFrame${frameSuffix(state, "Unallocated")}`,
};

/** The frame of the ascendancy of the node, such as `PathfinderFrameSmallAllocated`. */
function ascendancyFrame(manifest: GameAssetManifest, input: NodeArtInput): SpriteRef | undefined {
  const { node, state } = input;
  if (node.ascendancy_name === null || node.kind === "start") {
    return undefined;
  }
  const size = node.kind === "normal" ? "Small" : "Large";
  const key = `${node.ascendancy_name}Frame${size}${frameSuffix(state, "Normal")}`;
  return refIn(manifest, FRAME_CATEGORY, key);
}

function frameKey(input: NodeArtInput): string | undefined {
  const { node, state } = input;
  if (node.kind !== "start") {
    return GENERIC_FRAMES[node.kind]?.(state);
  }
  // Upstream draws no frame on class starts. Ascendancy starts show the middle emblem.
  return node.ascendancy_name === null ? undefined : "AscendancyMiddle";
}

function poe2Frame(manifest: GameAssetManifest, input: NodeArtInput): SpriteRef | undefined {
  const frame =
    ascendancyFrame(manifest, input) ?? refIn(manifest, FRAME_CATEGORY, frameKey(input));
  return sized(frame, targetSize(input.node).frame);
}

function poe2Icon(manifest: GameAssetManifest, input: NodeArtInput): SpriteRef | undefined {
  const { node } = input;
  if (node.kind === "socket" || node.kind === "start") {
    return undefined;
  }
  const [first, second] = input.allocated
    ? ["skills", "skillsDisabled"]
    : ["skillsDisabled", "skills"];
  const icon = refIn(manifest, first, node.icon) ?? refIn(manifest, second, node.icon);
  return sized(icon, targetSize(node).icon);
}

function poe2Jewel(manifest: GameAssetManifest, input: NodeArtInput): SpriteRef | undefined {
  const { node } = input;
  if (node.kind !== "socket" || !input.allocated || input.jewel === undefined) {
    return undefined;
  }
  const jewel = refIn(manifest, "jewelSockets", poe2JewelSocket(manifest, input.jewel));
  return sized(jewel, targetSize(node).frame);
}

function poe2Effect(manifest: GameAssetManifest, input: NodeArtInput): SpriteRef | undefined {
  if (!input.allocated) {
    return undefined;
  }
  const effect = refIn(manifest, "masteryActiveEffect", input.node.active_effect_image);
  return sized(effect, EFFECT_RADIUS);
}

/** The `PoE` 2 sprites of a node, as upstream `PassiveTreeView.lua` picks them. */
function poe2NodeArt(manifest: GameAssetManifest, input: NodeArtInput): NodeArt {
  if (input.node.kind === "start" && input.node.ascendancy_name === null) {
    return { clipIcon: false, hidden: true };
  }
  return {
    clipIcon: input.node.kind !== "mastery",
    effect: poe2Effect(manifest, input),
    frame: poe2Frame(manifest, input),
    icon: poe2Icon(manifest, input),
    jewel: poe2Jewel(manifest, input),
  };
}

export { poe2JewelSocket, poe2NodeArt };
