// Zero reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

// A ternary picks one of two upstream sprite keys more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

import type { FrameState, NodeArt, NodeArtInput } from "./node-art";
import type { GameAssetManifest, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { categoryWith, frameSuffix, itemLines, refIn } from "./node-art";
import type { SpriteRef } from "./sprite-art";

/** Class art of each `PoE` 1 class start node, by upstream node name (`classArt` upstream). */
const START_ART: Readonly<Record<string, string>> = {
  DUELIST: "centerduelist",
  MARAUDER: "centermarauder",
  RANGER: "centerranger",
  SEVEN: "centerscion",
  SIX: "centershadow",
  TEMPLAR: "centertemplar",
  WITCH: "centerwitch",
};

/** Socket art by jewel base, as upstream `GetJewelSocketOverlay`. */
const JEWEL_SOCKETS: readonly (readonly [RegExp, string])[] = [
  [/^Crimson Jewel$/u, "JewelSocketActiveRed"],
  [/^Viridian Jewel$/u, "JewelSocketActiveGreen"],
  [/^Cobalt Jewel$/u, "JewelSocketActiveBlue"],
  [/^Prismatic Jewel$/u, "JewelSocketActivePrismatic"],
  [/^Timeless Jewel$/u, "JewelSocketActiveLegion"],
  [/^(?:Murderous|Searching|Hypnotic|Ghastly) Eye Jewel$/u, "JewelSocketActiveAbyss"],
];

/** Cluster jewels always use the alternate art. */
const CLUSTER_SOCKETS: readonly (readonly [RegExp, string])[] = [
  [/^Large Cluster Jewel$/u, "JewelSocketActiveAltPurple"],
  [/^Medium Cluster Jewel$/u, "JewelSocketActiveAltBlue"],
  [/^Small Cluster Jewel$/u, "JewelSocketActiveAltRed"],
];

/** The ascendancy art categories: the `*Bloodline` sheets, then `ascendancy`. */
function ascendancyCategories(manifest: GameAssetManifest): readonly string[] {
  const bloodlines = Object.keys(manifest.tree_sprites).filter((category) =>
    category.endsWith("Bloodline"),
  );
  return [...bloodlines, "ascendancy"];
}

/** The `Classes<Name>` key of an ascendancy, as upstream uses the id without spaces. */
function classesKey(ascendancy: string): string {
  return `Classes${ascendancy.replaceAll(/[^A-Za-z0-9]/gu, "")}`;
}

/**
 * The category of the art of the ascendancy: the bloodline sheet that has its `Classes<Name>`
 * sprite, else `ascendancy`.
 */
function ascendancyCategory(manifest: GameAssetManifest, ascendancy: string): string {
  const categories = ascendancyCategories(manifest);
  return categoryWith(manifest, categories, classesKey(ascendancy)) ?? "ascendancy";
}

/** The `Classes<Name>` background art of an ascendancy. */
function poe1AscendancyArt(manifest: GameAssetManifest, ascendancy: string): SpriteRef | undefined {
  const key = classesKey(ascendancy);
  const category = categoryWith(manifest, ascendancyCategories(manifest), key);
  if (category === undefined) {
    return undefined;
  }
  return { category, key };
}

/** The socket art of the jewel in `text`. Basic jewels in cluster sockets use the alternate art. */
function poe1JewelSocket(text: string, clusterSocket: boolean): string | undefined {
  const lines = itemLines(text);
  for (const [pattern, key] of CLUSTER_SOCKETS) {
    if (lines.some((line) => pattern.test(line))) {
      return key;
    }
  }
  for (const [pattern, key] of JEWEL_SOCKETS) {
    if (lines.some((line) => pattern.test(line))) {
      return clusterSocket ? `${key}Alt` : key;
    }
  }
  return undefined;
}

function startArt(manifest: GameAssetManifest, input: NodeArtInput): NodeArt {
  const { node } = input;
  if (node.ascendancy_name !== null) {
    const category = ascendancyCategory(manifest, node.ascendancy_name);
    return { clipIcon: false, frame: refIn(manifest, category, "AscendancyMiddle") };
  }
  const art = START_ART[node.name.toUpperCase()];
  const key = input.allocated && art !== undefined ? art : "PSStartNodeBackgroundInactive";
  return { clipIcon: false, frame: refIn(manifest, "startNode", key) };
}

function socketArt(manifest: GameAssetManifest, input: NodeArtInput): NodeArt {
  const { state, clusterSocket } = input;
  const frameKey = clusterSocket
    ? {
        alloc: "JewelSocketAltActive",
        path: "JewelSocketAltCanAllocate",
        unalloc: "JewelSocketAltNormal",
      }[state]
    : `JewelFrame${frameSuffix(state, "Unallocated")}`;
  const jewel =
    input.allocated && input.jewel !== undefined
      ? refIn(manifest, "jewel", poe1JewelSocket(input.jewel, clusterSocket))
      : undefined;
  return { clipIcon: false, frame: refIn(manifest, "frame", frameKey), jewel };
}

function masteryArt(manifest: GameAssetManifest, input: NodeArtInput): NodeArt {
  const { node } = input;
  if (node.mastery_effects.length === 0) {
    return { clipIcon: false, icon: refIn(manifest, "mastery", node.icon) };
  }
  const inactive = node.inactive_icon ?? node.icon;
  if (input.allocated) {
    return {
      clipIcon: false,
      effect: refIn(manifest, "masteryActiveEffect", node.active_effect_image),
      icon: refIn(manifest, "masteryActiveSelected", node.active_icon ?? node.icon),
    };
  }
  if (input.connected || input.state !== "unalloc") {
    return { clipIcon: false, icon: refIn(manifest, "masteryConnected", inactive) };
  }
  return { clipIcon: false, icon: refIn(manifest, "masteryInactive", inactive) };
}

function ascendancyFrame(
  manifest: GameAssetManifest,
  node: TreeNodeView,
  state: FrameState,
): SpriteRef | undefined {
  const size = node.kind === "normal" ? "Small" : "Large";
  const category = ascendancyCategory(manifest, node.ascendancy_name ?? "");
  return refIn(manifest, category, `AscendancyFrame${size}${frameSuffix(state, "Normal")}`);
}

/** The `PSSkillFrame` suffix of each state. */
const SKILL_FRAME_SUFFIX: Readonly<Record<FrameState, string>> = {
  alloc: "Active",
  path: "Highlighted",
  unalloc: "",
};

function skillFrame(manifest: GameAssetManifest, input: NodeArtInput): SpriteRef | undefined {
  const { node, state } = input;
  if (node.ascendancy_name !== null) {
    return ascendancyFrame(manifest, node, state);
  }
  if (node.kind === "normal") {
    return refIn(manifest, "frame", `PSSkillFrame${SKILL_FRAME_SUFFIX[state]}`);
  }
  const suffix = frameSuffix(state, "Unallocated");
  if (node.kind === "keystone") {
    return refIn(manifest, "frame", `KeystoneFrame${suffix}`);
  }
  // Upstream shows blighted frames on anointed notables.
  const prefix = input.anointed ? "BlightedNotableFrame" : "NotableFrame";
  return (
    refIn(manifest, "frame", `${prefix}${suffix}`) ??
    refIn(manifest, "frame", `NotableFrame${suffix}`)
  );
}

function skillArt(manifest: GameAssetManifest, input: NodeArtInput): NodeArt {
  const { node } = input;
  const activity = input.allocated ? "Active" : "Inactive";
  return {
    clipIcon: true,
    frame: skillFrame(manifest, input),
    icon: refIn(manifest, `${node.kind}${activity}`, node.icon),
  };
}

type ArtPicker = (manifest: GameAssetManifest, input: NodeArtInput) => NodeArt;

const ART_PICKERS: Readonly<Record<TreeNodeKind, ArtPicker>> = {
  keystone: skillArt,
  mastery: masteryArt,
  normal: skillArt,
  notable: skillArt,
  socket: socketArt,
  start: startArt,
};

/** The `PoE` 1 sprites of a node, as upstream `PassiveTreeView.lua` picks them. */
function poe1NodeArt(manifest: GameAssetManifest, input: NodeArtInput): NodeArt {
  return ART_PICKERS[input.node.kind](manifest, input);
}

export { poe1AscendancyArt, poe1JewelSocket, poe1NodeArt };
