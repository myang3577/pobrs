// Zero reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

// A ternary picks one of two upstream sprite keys more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

import type { FrameState, NodeArt, NodeArtInput } from "./node-art";
import type { GameAssetManifest, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { categoryWith, containsWholePhrase, frameSuffix, itemHeaderLines, refIn } from "./node-art";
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

/** Cluster jewel bases (longest first). Cluster jewels always use alternate art. */
const CLUSTER_SOCKET_BASES: readonly (readonly [string, string])[] = [
  ["Medium Cluster Jewel", "JewelSocketActiveAltBlue"],
  ["Large Cluster Jewel", "JewelSocketActiveAltPurple"],
  ["Small Cluster Jewel", "JewelSocketActiveAltRed"],
];

/** Basic, Abyss, and Timeless jewel bases (longest first), as upstream `GetJewelSocketOverlay`. */
const JEWEL_SOCKET_BASES: readonly (readonly [string, string])[] = [
  ["Murderous Eye Jewel", "JewelSocketActiveAbyss"],
  ["Searching Eye Jewel", "JewelSocketActiveAbyss"],
  ["Hypnotic Eye Jewel", "JewelSocketActiveAbyss"],
  ["Ghastly Eye Jewel", "JewelSocketActiveAbyss"],
  ["Prismatic Jewel", "JewelSocketActivePrismatic"],
  ["Viridian Jewel", "JewelSocketActiveGreen"],
  ["Timeless Jewel", "JewelSocketActiveLegion"],
  ["Crimson Jewel", "JewelSocketActiveRed"],
  ["Cobalt Jewel", "JewelSocketActiveBlue"],
];

/** Ranger's `Warden` uses standard ascendancy frames even when a bloodline has `ClassesWarden`. */
const STANDARD_ASCENDANCY_FRAMES = new Set(["warden"]);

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
 * The category of the node frames of the ascendancy: the bloodline sheet that has its
 * `Classes<Name>` sprite (excluding `Warden`, which uses standard frames), else `ascendancy`.
 */
function ascendancyCategory(manifest: GameAssetManifest, ascendancy: string): string {
  if (STANDARD_ASCENDANCY_FRAMES.has(ascendancy.trim().toLowerCase())) {
    return "ascendancy";
  }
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

function matchSocketBase(
  lines: readonly string[],
  bases: readonly (readonly [string, string])[],
): string | undefined {
  for (const [base, key] of bases) {
    if (lines.includes(base)) {
      return key;
    }
  }
  for (const [base, key] of bases) {
    if (lines.some((line) => containsWholePhrase(line, base))) {
      return key;
    }
  }
  return undefined;
}

/**
 * The socket art of the jewel in `text` (matching header lines for normal, magic, rare, unique,
 * and Synthesised jewels). Basic jewels in expansion or cluster sockets use alternate art.
 */
function poe1JewelSocket(text: string, useAltArt: boolean): string | undefined {
  const lines = itemHeaderLines(text);
  const cluster = matchSocketBase(lines, CLUSTER_SOCKET_BASES);
  if (cluster !== undefined) {
    return cluster;
  }
  const baseKey = matchSocketBase(lines, JEWEL_SOCKET_BASES);
  if (baseKey === undefined) {
    return undefined;
  }
  return useAltArt ? `${baseKey}Alt` : baseKey;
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
  const { node, state, clusterSocket } = input;
  const useAltSocket = node.is_expansion_socket === true || clusterSocket;
  const frameKey = useAltSocket
    ? {
        alloc: "JewelSocketAltActive",
        path: "JewelSocketAltCanAllocate",
        unalloc: "JewelSocketAltNormal",
      }[state]
    : `JewelFrame${frameSuffix(state, "Unallocated")}`;
  const jewel =
    input.allocated && input.jewel !== undefined
      ? refIn(manifest, "jewel", poe1JewelSocket(input.jewel, useAltSocket))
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
