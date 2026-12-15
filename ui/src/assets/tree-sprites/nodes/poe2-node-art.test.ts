// Upstream sprite sizes and node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { artInput as input, poe2Sprites, treeNode } from "../sprite-fixtures";
import { poe2NodeArt } from "./poe2-node-art";
import { versionArtOf } from "../version-fixtures";

const POE2 = versionArtOf("poe2", poe2Sprites());
const POE2_ICON = "Art/2DArt/SkillIcons/passives/LightningDamagenode.png";

describe("poE 2 node art", () => {
  it("uses skills or half-gray skills icons with the upstream target sizes", () => {
    const normal = treeNode(1, { icon: POE2_ICON });
    expect(poe2NodeArt(POE2, input(normal, "alloc"))).toMatchObject({
      frame: { category: "frame", key: "PSSkillFrameActive", radius: 54 },
      icon: { category: "skills", key: POE2_ICON, radius: 37 },
    });
    const notable = treeNode(2, { icon: POE2_ICON, kind: "notable" });
    expect(poe2NodeArt(POE2, input(notable, "unalloc"))).toMatchObject({
      frame: { key: "NotableFrameUnallocated", radius: 80 },
      icon: { category: "skillsDisabled", radius: 54 },
    });
  });

  it("draws the icon in full color only when the input asks for it", () => {
    const normal = treeNode(1, { icon: POE2_ICON });
    expect(poe2NodeArt(POE2, input(normal, "unalloc", { fullIcon: true })).icon).toMatchObject({
      category: "skills",
    });
    expect(poe2NodeArt(POE2, input(normal, "alloc", { fullIcon: false })).icon).toMatchObject({
      category: "skillsDisabled",
    });
  });

  it("uses the frame of the node itself before the frame of its type", () => {
    const overlay = {
      alloc: "AscendancyFrameNormalAllocated",
      path: "AscendancyFrameNormalCanAllocate",
      unalloc: "AscendancyFrameNormalUnallocated",
    };
    const node = treeNode(3, {
      ascendancy_name: "Pathfinder",
      icon: POE2_ICON,
      node_overlay: overlay,
    });
    expect(poe2NodeArt(POE2, input(node, "alloc")).frame).toStrictEqual({
      category: "frame",
      key: "AscendancyFrameNormalAllocated",
      radius: 80,
    });
    const oracle = treeNode(7, {
      icon: POE2_ICON,
      node_overlay: {
        alloc: "OracleFrameAllocated",
        path: "OracleFrameCanAllocate",
        unalloc: "OracleFrameUnallocated",
      },
    });
    expect(poe2NodeArt(POE2, input(oracle, "path")).frame).toStrictEqual({
      category: "frame",
      key: "OracleFrameCanAllocate",
      radius: 54,
    });
  });

  it("shows the middle emblem of an ascendancy start and nothing on a class start", () => {
    const start = treeNode(4, {
      ascendancy_name: "Pathfinder",
      kind: "start",
      node_overlay: {
        alloc: "AscendancyFrameNormalAllocated",
        path: "AscendancyFrameNormalCanAllocate",
        unalloc: "AscendancyFrameNormalUnallocated",
      },
    });
    expect(poe2NodeArt(POE2, input(start, "alloc")).frame).toMatchObject({
      category: "frame",
      key: "AscendancyMiddle",
    });
    // Upstream draws the emblem of an unallocated ascendancy start half gray.
    expect(poe2NodeArt(POE2, input(start, "unalloc")).frame).toMatchObject({
      category: "frameDisabled",
      key: "AscendancyMiddle",
    });
    const classStart = treeNode(5, { kind: "start" });
    expect(poe2NodeArt(POE2, input(classStart, "alloc"))).toStrictEqual({
      clipIcon: false,
      hidden: true,
    });
  });

  it("frames a socket with the jewel frame of its state, and 1.0 has no jewel art", () => {
    const socket = treeNode(6, { kind: "socket" });
    expect(
      poe2NodeArt(POE2, input(socket, "alloc", { jewel: "Megalomaniac\nDiamond" })),
    ).toStrictEqual({
      clipIcon: false,
      effect: undefined,
      frame: { category: "frame", key: "JewelFrameAllocated", radius: 76 },
      icon: undefined,
      jewel: undefined,
    });
  });

  it("draws a notable that holds a jewel as a socket of size 80 without an icon", () => {
    const phylactery = treeNode(17_788, {
      ascendancy_name: "Lich",
      contain_jewel_socket: true,
      icon: POE2_ICON,
      kind: "notable",
      name: "Crystalline Phylactery",
      node_overlay: {
        alloc: "JewelSocketAltActive",
        path: "JewelSocketAltCanAllocate",
        unalloc: "JewelSocketAltNormal",
      },
    });
    // Upstream draws its frame as the icon of the node: half gray unless the icon is full.
    expect(poe2NodeArt(POE2, input(phylactery, "path"))).toStrictEqual({
      clipIcon: false,
      effect: undefined,
      frame: { category: "frameDisabled", key: "JewelSocketAltCanAllocate", radius: 80 },
      icon: undefined,
      jewel: undefined,
    });
    expect(poe2NodeArt(POE2, input(phylactery, "path", { fullIcon: true })).frame?.category).toBe(
      "frame",
    );
  });
});
