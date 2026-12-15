// Upstream sprite keys and target sizes read clearer as literals.

// A ternary picks one of two upstream sprite keys more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

import type { FrameState, NodeArt, NodeArtInput } from "./node-art";
import type { GameAssetManifest, TreeNodeKind, TreeNodeView } from "../../../backend/types";
import { frameSuffix, refIn, sized } from "./node-art";
import type { SpriteRef } from "../sprite-art";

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

/** A notable that holds a jewel draws as a socket at this half size, frame and icon. */
const JEWEL_NOTABLE_SIZE: TargetSize = { frame: 80, icon: 80 };

function targetSize(node: TreeNodeView): TargetSize {
  if (node.contain_jewel_socket === true) {
    return JEWEL_NOTABLE_SIZE;
  }
  if (node.ascendancy_name !== null && (node.kind === "normal" || node.kind === "notable")) {
    return ASCENDANCY_SIZES[node.kind];
  }
  return TARGET_SIZES[node.kind];
}

const GENERIC_FRAMES: Readonly<Partial<Record<TreeNodeKind, (state: FrameState) => string>>> = {
  keystone: (state) => `KeystoneFrame${frameSuffix(state, "Unallocated")}`,
  normal: (state) => `PSSkillFrame${{ alloc: "Active", path: "Highlighted", unalloc: "" }[state]}`,
  notable: (state) => `NotableFrame${frameSuffix(state, "Unallocated")}`,
  socket: (state) => `JewelFrame${frameSuffix(state, "Unallocated")}`,
};

/**
 * The frame of the node, as upstream `PassiveTreeView.lua`: the frame of the node itself, such as
 * an ascendancy or Oracle frame, else the frame of its node type.
 */
function frameKey(input: NodeArtInput): string | undefined {
  const { node, state } = input;
  if (node.kind !== "start") {
    return node.node_overlay?.[state] ?? GENERIC_FRAMES[node.kind]?.(state);
  }
  // Upstream draws no frame on class starts. Ascendancy starts show the middle emblem.
  return node.ascendancy_name === null ? undefined : "AscendancyMiddle";
}

/**
 * The sheet of the frame: `frame`, or its half-gray copy. Upstream draws the emblem of an
 * unallocated ascendancy start half gray, and the frame of a notable that holds a jewel as its
 * icon (`shouldFadeOut`, `PassiveTreeView.lua`).
 */
function frameCategory(input: NodeArtInput): string {
  const { node } = input;
  const faded =
    (node.kind === "start" && !input.allocated) ||
    (node.contain_jewel_socket === true && !input.fullIcon);
  return faded ? "frameDisabled" : "frame";
}

function poe2Frame(manifest: GameAssetManifest, input: NodeArtInput): SpriteRef | undefined {
  const ref = refIn(manifest, frameCategory(input), frameKey(input));
  return sized(ref, targetSize(input.node).frame);
}

/** Upstream draws a socket, or a notable that holds a jewel, as its frame without an icon. */
function isSocketArt(node: TreeNodeView): boolean {
  return node.kind === "socket" || node.contain_jewel_socket === true;
}

function poe2Icon(manifest: GameAssetManifest, input: NodeArtInput): SpriteRef | undefined {
  const { node } = input;
  if (isSocketArt(node) || node.kind === "start") {
    return undefined;
  }
  const category = input.fullIcon ? "skills" : "skillsDisabled";
  return sized(refIn(manifest, category, node.icon), targetSize(node).icon);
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
    clipIcon: input.node.kind !== "mastery" && !isSocketArt(input.node),
    effect: poe2Effect(manifest, input),
    frame: poe2Frame(manifest, input),
    icon: poe2Icon(manifest, input),
  };
}

export { poe2NodeArt };
