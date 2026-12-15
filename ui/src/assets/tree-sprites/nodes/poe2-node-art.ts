// Upstream sprite keys and target sizes read clearer as literals.

// A ternary picks one of two upstream sprite keys more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

import type { FrameState, NodeArt, NodeArtInput } from "./node-art";
import type {
  SpriteRect,
  TreeNodeKind,
  TreeNodeView,
  TreeVersionArt,
} from "../../../backend/types";
import { containsWholePhrase, frameSuffix, itemHeaderLines, refIn, sized } from "./node-art";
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
 * The sheet of the frame: `frame`, or its half-gray copy. The export sorts the frames of trees
 * before 1.0 into the same categories. Upstream draws the emblem of an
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

function poe2Frame(art: TreeVersionArt, input: NodeArtInput): SpriteRef | undefined {
  const ref = refIn(art, frameCategory(input), frameKey(input));
  return sized(ref, targetSize(input.node).frame);
}

/** Upstream draws a socket, or a notable that holds a jewel, as its frame without an icon. */
function isSocketArt(node: TreeNodeView): boolean {
  return node.kind === "socket" || node.contain_jewel_socket === true;
}

function poe2Icon(art: TreeVersionArt, input: NodeArtInput): SpriteRef | undefined {
  const { node } = input;
  if (isSocketArt(node) || node.kind === "start") {
    return undefined;
  }
  const category = input.fullIcon ? "skills" : "skillsDisabled";
  return sized(refIn(art, category, node.icon), targetSize(node).icon);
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
 * The `jewelSockets` key of the jewel in `text`, as upstream picks the art of a socketed jewel:
 * the art of a unique jewel by its name, else of the jewel base. Checks exact header lines
 * first, then base names inside the title lines (longest key first, for example
 * `Time-Lost Ruby` before `Ruby`). Only trees before 1.0 have jewel art.
 */
function poe2JewelSocket(art: TreeVersionArt, text: string): string | undefined {
  const sockets = art.sprites["jewelSockets"];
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

/** The art of the jewel in an allocated socket, above its frame. */
function poe2Jewel(art: TreeVersionArt, input: NodeArtInput): SpriteRef | undefined {
  const { node } = input;
  if (!isSocketArt(node) || !input.allocated || input.jewel === undefined) {
    return undefined;
  }
  const jewel = refIn(art, "jewelSockets", poe2JewelSocket(art, input.jewel));
  return sized(jewel, targetSize(node).frame);
}

function poe2Effect(art: TreeVersionArt, input: NodeArtInput): SpriteRef | undefined {
  if (!input.allocated) {
    return undefined;
  }
  const effect = refIn(art, "masteryActiveEffect", input.node.active_effect_image);
  return sized(effect, EFFECT_RADIUS);
}

/** The `PoE` 2 sprites of a node, as upstream `PassiveTreeView.lua` picks them. */
function poe2NodeArt(art: TreeVersionArt, input: NodeArtInput): NodeArt {
  if (input.node.kind === "start" && input.node.ascendancy_name === null) {
    return { clipIcon: false, hidden: true };
  }
  return {
    clipIcon: input.node.kind !== "mastery" && !isSocketArt(input.node),
    effect: poe2Effect(art, input),
    frame: poe2Frame(art, input),
    icon: poe2Icon(art, input),
    jewel: poe2Jewel(art, input),
  };
}

export { poe2NodeArt };
