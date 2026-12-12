// Upstream sprite sizes and node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { FrameState, NodeArtInput } from "./node-art";
import { describe, expect, it } from "vitest";
import { manifestOf, poe1Sprites, poe2Sprites, treeNode } from "./sprite-fixtures";
import { poe1AscendancyArt, poe1JewelSocket, poe1NodeArt } from "./poe1-node-art";
import { poe2JewelSocket, poe2NodeArt } from "./poe2-node-art";
import type { TreeNodeView } from "../../backend/types";

const POE1 = manifestOf("poe1", poe1Sprites());
const POE2 = manifestOf("poe2", poe2Sprites());
const ICON = "Art/2DArt/SkillIcons/passives/2handeddamage.png";
const POE2_ICON = "Art/2DArt/SkillIcons/passives/LightningDamagenode.dds";

function input(
  node: TreeNodeView,
  state: FrameState,
  extra: Partial<NodeArtInput> = {},
): NodeArtInput {
  return {
    allocated: state === "alloc",
    anointed: false,
    clusterSocket: false,
    connected: false,
    node,
    state,
    ...extra,
  };
}

describe("poE 1 node art", () => {
  it("picks active or inactive icons and the frame of each state", () => {
    const normal = treeNode(1, { icon: ICON });
    expect(poe1NodeArt(POE1, input(normal, "alloc"))).toMatchObject({
      clipIcon: true,
      frame: { category: "frame", key: "PSSkillFrameActive" },
      icon: { category: "normalActive", key: ICON },
    });
    expect(poe1NodeArt(POE1, input(normal, "path"))).toMatchObject({
      frame: { key: "PSSkillFrameHighlighted" },
      icon: { category: "normalInactive" },
    });
    expect(poe1NodeArt(POE1, input(normal, "unalloc")).frame?.key).toBe("PSSkillFrame");
  });

  it("uses notable, keystone, and anointed notable frames", () => {
    const notable = treeNode(2, { icon: ICON, kind: "notable" });
    expect(poe1NodeArt(POE1, input(notable, "unalloc")).frame?.key).toBe("NotableFrameUnallocated");
    expect(poe1NodeArt(POE1, input(notable, "alloc", { anointed: true })).frame?.key).toBe(
      "BlightedNotableFrameAllocated",
    );
    const keystone = treeNode(3, { icon: ICON, kind: "keystone" });
    expect(poe1NodeArt(POE1, input(keystone, "path"))).toMatchObject({
      frame: { key: "KeystoneFrameCanAllocate" },
      icon: { category: "keystoneInactive" },
    });
  });

  it("uses the ascendancy frames, from a bloodline sheet when it has the ascendancy", () => {
    const slayer = treeNode(4, { ascendancy: true, ascendancy_name: "Slayer", icon: ICON });
    expect(poe1NodeArt(POE1, input(slayer, "path")).frame).toStrictEqual({
      category: "ascendancy",
      key: "AscendancyFrameSmallCanAllocate",
    });
    const trialmaster = treeNode(5, {
      ascendancy: true,
      ascendancy_name: "Trialmaster",
      icon: ICON,
    });
    expect(poe1NodeArt(POE1, input(trialmaster, "alloc")).frame?.category).toBe(
      "trialmasterBloodline",
    );
    // Legacy classes (Warden, Warlock, Primalist) use standard ascendancy node frames even though
    // `azmeriBloodline` carries their `Classes*` background emblems.
    for (const legacy of ["Warden", "Warlock", "Primalist"]) {
      const node = treeNode(12, { ascendancy: true, ascendancy_name: legacy, icon: ICON });
      expect(poe1NodeArt(POE1, input(node, "alloc")).frame?.category).toBe("ascendancy");
      expect(poe1AscendancyArt(POE1, legacy)).toStrictEqual({
        category: "azmeriBloodline",
        key: `Classes${legacy}`,
      });
    }
    const azmeri = treeNode(14, { ascendancy: true, ascendancy_name: "Azmeri", icon: ICON });
    expect(poe1NodeArt(POE1, input(azmeri, "alloc")).frame?.category).toBe("azmeriBloodline");
  });

  it("picks the mastery icon of each state and the effect of an allocated mastery", () => {
    const mastery = treeNode(6, {
      active_effect_image: "Art/Effect.png",
      active_icon: "Art/Active.png",
      granted_skills: [],
      inactive_icon: "Art/Inactive.png",
      kind: "mastery",
      mastery_effects: [{ id: 1, stats: [], unsupported_lines: [] }],
      threshold_attributes: [],
      unsupported_lines: [],
    });
    expect(poe1NodeArt(POE1, input(mastery, "alloc"))).toMatchObject({
      clipIcon: false,
      effect: { category: "masteryActiveEffect", key: "Art/Effect.png" },
      icon: { category: "masteryActiveSelected", key: "Art/Active.png" },
    });
    expect(poe1NodeArt(POE1, input(mastery, "unalloc", { connected: true })).icon?.category).toBe(
      "masteryConnected",
    );
    expect(poe1NodeArt(POE1, input(mastery, "unalloc")).icon?.category).toBe("masteryInactive");
    const blank = treeNode(7, {
      icon: "Art/2DArt/SkillIcons/passives/MasteryBlank.png",
      kind: "mastery",
    });
    expect(poe1NodeArt(POE1, input(blank, "unalloc")).icon?.category).toBe("mastery");
  });

  it("frames sockets and shows the socketed jewel, with alternate art in cluster sockets", () => {
    const socket = treeNode(8, { kind: "socket" });
    expect(
      poe1NodeArt(POE1, input(socket, "alloc", { jewel: "Rarity: Rare\nFoo\nCobalt Jewel" })),
    ).toMatchObject({
      frame: { key: "JewelFrameAllocated" },
      jewel: { category: "jewel", key: "JewelSocketActiveBlue" },
    });
    expect(poe1NodeArt(POE1, input(socket, "unalloc")).jewel).toBeUndefined();
    const cluster = poe1NodeArt(
      POE1,
      input(socket, "alloc", { clusterSocket: true, jewel: "Crimson Jewel" }),
    );
    expect([cluster.frame?.key, cluster.jewel?.key]).toStrictEqual([
      "JewelSocketAltActive",
      "JewelSocketActiveRedAlt",
    ]);

    const expansionSocket = treeNode(13, { is_expansion_socket: true, kind: "socket" });
    const expansion = poe1NodeArt(
      POE1,
      input(expansionSocket, "alloc", { jewel: "Crimson Jewel" }),
    );
    expect([expansion.frame?.key, expansion.jewel?.key]).toStrictEqual([
      "JewelSocketAltActive",
      "JewelSocketActiveRedAlt",
    ]);

    // Putrid Seed (Blightcore / Mycelium Core) uses non-Alt frames even in an expansion socket.
    const putridSeed = poe1NodeArt(
      POE1,
      input(expansionSocket, "alloc", { jewel: "Rarity: UNIQUE\nPutrid Seed\nMycelium Core" }),
    );
    expect([putridSeed.frame?.key, putridSeed.jewel?.key]).toStrictEqual([
      "JewelFrameAllocated",
      "JewelSocketActiveBlightcore",
    ]);
  });

  it("uses Azmeri frames and CharmSocketActive overlays for PoE 1 Charm Sockets", () => {
    const charmSocket = treeNode(15, {
      ascendancy: true,
      ascendancy_name: "Primalist",
      kind: "socket",
      name: "Charm Socket",
    });
    expect(poe1NodeArt(POE1, input(charmSocket, "unalloc")).frame?.key).toBe(
      "AzmeriJewelFrameUnallocated",
    );
    expect(poe1NodeArt(POE1, input(charmSocket, "path")).frame?.key).toBe(
      "AzmeriJewelFrameCanAllocate",
    );
    const ursine = poe1NodeArt(
      POE1,
      input(charmSocket, "alloc", { jewel: "Rarity: MAGIC\nStout Ursine Charm of the Bear" }),
    );
    expect([ursine.frame?.key, ursine.jewel?.key]).toStrictEqual([
      "AzmeriJewelFrameAllocated",
      "CharmSocketActiveStr",
    ]);
    expect(
      poe1NodeArt(POE1, input(charmSocket, "alloc", { jewel: "Corvine Charm" })).jewel?.key,
    ).toBe("CharmSocketActiveInt");
    expect(
      poe1NodeArt(POE1, input(charmSocket, "alloc", { jewel: "Lupine Charm" })).jewel?.key,
    ).toBe("CharmSocketActiveDex");
  });

  it("maps jewel bases including magic and Synthesised headers to the upstream socket art", () => {
    expect([
      poe1JewelSocket("Timeless Jewel", false),
      poe1JewelSocket("Murderous Eye Jewel", false),
      poe1JewelSocket("Large Cluster Jewel", true),
    ]).toStrictEqual([
      "JewelSocketActiveLegion",
      "JewelSocketActiveAbyss",
      "JewelSocketActiveAltPurple",
    ]);
    expect(
      poe1JewelSocket("Rarity: MAGIC\nVivid Crimson Jewel of Focus\n--------\nCobalt Jewel", false),
    ).toBe("JewelSocketActiveRed");
    expect(
      poe1JewelSocket(
        "Rarity: RARE\nDoom Eye\nSynthesised Searching Eye Jewel\nImplicits: 1",
        false,
      ),
    ).toBe("JewelSocketActiveAbyss");
    expect(poe1JewelSocket("Ruby", false)).toBeUndefined();
  });

  it("uses the class art of an allocated start and the middle emblem of ascendancy starts", () => {
    const start = treeNode(9, { kind: "start", name: "MARAUDER" });
    expect(poe1NodeArt(POE1, input(start, "alloc")).frame?.key).toBe("centermarauder");
    expect(poe1NodeArt(POE1, input(start, "unalloc")).frame?.key).toBe(
      "PSStartNodeBackgroundInactive",
    );
    const ascendancyStart = treeNode(10, { ascendancy_name: "Slayer", kind: "start" });
    expect(poe1NodeArt(POE1, input(ascendancyStart, "alloc")).frame?.key).toBe("AscendancyMiddle");
  });

  it("leaves out art that the manifest lacks", () => {
    const missing = treeNode(11, { icon: "Art/Missing.png", kind: "keystone" });
    const art = poe1NodeArt(POE1, input(missing, "alloc"));
    expect(art.icon).toBeUndefined();
    expect(art.frame).toBeUndefined();
  });
});

describe("poE 2 node art", () => {
  it("uses skills or disabled skills icons with the upstream target sizes", () => {
    const normal = treeNode(1, { icon: POE2_ICON });
    expect(poe2NodeArt(POE2, input(normal, "alloc"))).toMatchObject({
      frame: { category: "groupBackground", key: "PSSkillFrameActive", radius: 54 },
      icon: { category: "skills", key: POE2_ICON, radius: 37 },
    });
    const notable = treeNode(2, { icon: POE2_ICON, kind: "notable" });
    expect(poe2NodeArt(POE2, input(notable, "unalloc"))).toMatchObject({
      frame: { key: "NotableFrameUnallocated", radius: 80 },
      icon: { category: "skillsDisabled", radius: 54 },
    });
  });

  it("uses the frames of the ascendancy and the middle emblem of its start", () => {
    const node = treeNode(3, { ascendancy_name: "Pathfinder", icon: POE2_ICON });
    expect(poe2NodeArt(POE2, input(node, "alloc")).frame).toStrictEqual({
      category: "groupBackground",
      key: "PathfinderFrameSmallAllocated",
      radius: 80,
    });
    const start = treeNode(4, { ascendancy_name: "Pathfinder", kind: "start" });
    expect(poe2NodeArt(POE2, input(start, "alloc")).frame?.key).toBe("AscendancyMiddle");
    const classStart = treeNode(5, { kind: "start" });
    expect(poe2NodeArt(POE2, input(classStart, "alloc"))).toStrictEqual({
      clipIcon: false,
      hidden: true,
    });
  });

  it("shows the socketed jewel by exact unique name first, then longest base name in header", () => {
    const socket = treeNode(6, { kind: "socket" });
    const unique = poe2NodeArt(POE2, input(socket, "alloc", { jewel: "Megalomaniac\nDiamond" }));
    expect(unique).toMatchObject({
      frame: { key: "JewelFrameAllocated", radius: 76 },
      jewel: { category: "jewelSockets", key: "Megalomaniac" },
    });
    expect(poe2JewelSocket(POE2, "Rarity: Rare\nGlyph Hope\nRuby")).toBe("Ruby");
    expect(
      poe2JewelSocket(
        POE2,
        "Rarity: MAGIC\nShimmering Time-Lost Sapphire of the Clouds\n--------\nRuby mod",
      ),
    ).toBe("Time-Lost Sapphire");
    expect(poe2JewelSocket(POE2, "Emerald")).toBeUndefined();
  });
});
