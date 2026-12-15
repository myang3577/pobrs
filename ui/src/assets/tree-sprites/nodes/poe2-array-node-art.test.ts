// Upstream sprite sizes and node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { artInput as input, treeNode } from "../sprite-fixtures";
import { poe2DdsSprites, versionArtOf } from "../version-fixtures";
import { poe2NodeArt } from "./poe2-node-art";

/** The art of a `PoE` 2 tree before 1.0, such as `0_5`, from its `.dds.zst` arrays. */
const POE2_0_5 = versionArtOf("poe2", poe2DdsSprites());
const ICON = "Art/2DArt/SkillIcons/passives/LightningDamagenode.dds";

describe("poE 2 node art of trees before 1.0", () => {
  it("draws the icons and frames of the tree version", () => {
    const notable = treeNode(1, { icon: ICON, kind: "notable" });
    expect(poe2NodeArt(POE2_0_5, input(notable, "unalloc"))).toStrictEqual({
      clipIcon: true,
      effect: undefined,
      frame: { category: "frame", key: "NotableFrameUnallocated", radius: 80 },
      icon: { category: "skillsDisabled", key: ICON, radius: 54 },
      jewel: undefined,
    });
    const normal = treeNode(2, { icon: ICON });
    const allocated = poe2NodeArt(POE2_0_5, input(normal, "alloc", { allocated: true }));
    expect(allocated.icon).toStrictEqual({ category: "skills", key: ICON, radius: 37 });
    expect(allocated.frame?.key).toBe("PSSkillFrameActive");
  });

  it("draws the ascendancy frame of the node and the middle emblem of an ascendancy start", () => {
    const node = treeNode(3, {
      ascendancy_name: "Abyssal Lich",
      icon: ICON,
      node_overlay: {
        alloc: "Abyssal LichFrameSmallAllocated",
        path: "Abyssal LichFrameSmallCanAllocate",
        unalloc: "Abyssal LichFrameSmallNormal",
      },
    });
    expect(poe2NodeArt(POE2_0_5, input(node, "alloc")).frame).toStrictEqual({
      category: "frame",
      key: "Abyssal LichFrameSmallAllocated",
      radius: 80,
    });
    const start = treeNode(4, { ascendancy_name: "Deadeye", kind: "start" });
    expect(poe2NodeArt(POE2_0_5, input(start, "alloc")).frame?.key).toBe("AscendancyMiddle");
  });

  it("draws the art of the jewel in an allocated socket above its frame", () => {
    const socket = treeNode(5, { kind: "socket" });
    function jewelArt(jewel: string, allocated = true): unknown {
      return poe2NodeArt(POE2_0_5, input(socket, "alloc", { allocated, jewel })).jewel;
    }
    expect(jewelArt("Ruby")).toStrictEqual({ category: "jewelSockets", key: "Ruby", radius: 76 });
    expect(jewelArt("Rarity: Rare\nGloom Spark\nTime-Lost Ruby")).toStrictEqual({
      category: "jewelSockets",
      key: "Time-Lost Ruby",
      radius: 76,
    });
    expect(jewelArt("Rarity: Unique\nUndying Hate\nDiamond")).toStrictEqual({
      category: "jewelSockets",
      key: "Undying Hate",
      radius: 76,
    });
    expect(jewelArt("Ruby", false)).toBeUndefined();
  });
});
