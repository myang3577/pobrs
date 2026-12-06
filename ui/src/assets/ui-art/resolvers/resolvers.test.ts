// Test fixtures mirror Rust SpriteRect fields (`x`, `y`, `w`, `h`) and Option::None `null`.
/* oxlint-disable eslint/id-length, eslint/no-magic-numbers, unicorn/no-null */

import type { GameAssetManifest, SpriteRect, TreeNodeView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { resolveGemBackground, resolveGemIcon } from "./gem-art";
import { resolveItemFlankingBadges, resolveItemHeaderArt } from "./item-art";
import { resolveSlotIconCandidates, resolveSlotIconUrl } from "./slot-art";
import { resolveOilArt } from "./oil-art";
import { resolvePassiveHeaderKeys } from "./passive-header-art";
import { resolvePortraitUrl } from "./portrait-art";

function makeRect(sheet: string, left: number, size = 64): SpriteRect {
  return { h: size, sheet, w: size, x: left, y: 0 };
}

const POE1_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: {
    juggernaut: "ascendants/juggernaut.jpeg",
    marauder: "ascendants/marauder.jpeg",
  },
  extra_images: [],
  game: "poe1",
  gem_backgrounds: {},
  gem_icons: {},
  tree_sprites: {},
  tree_version: "3_30",
  ui_icons: {
    ClearOil: "ui/oils/ClearOil.png",
    GoldenOil: "ui/oils/GoldenOil.png",
    ascendancypassiveheaderleft: "ui/ascendancypassiveheaderleft.png",
    ascendancypassiveheadermiddle: "ui/ascendancypassiveheadermiddle.png",
    ascendancypassiveheaderright: "ui/ascendancypassiveheaderright.png",
    eldericon: "ui/eldericon.png",
    exarchicon: "ui/exarchicon.png",
    fracturedicon: "ui/fracturedicon.png",
    icon_bow: "ui/icon_bow.png",
    icon_flask: "ui/icon_flask.png",
    icon_helmet: "ui/icon_helmet.png",
    icon_jewel: "ui/icon_jewel.png",
    icon_quiver: "ui/icon_quiver.png",
    icon_ring_left: "ui/icon_ring_left.png",
    icon_ring_right: "ui/icon_ring_right.png",
    icon_shield: "ui/icon_shield.png",
    icon_shield_swap: "ui/icon_shield_swap.png",
    jewelpassiveheaderleft: "ui/jewelpassiveheaderleft.png",
    jewelpassiveheadermiddle: "ui/jewelpassiveheadermiddle.png",
    jewelpassiveheaderright: "ui/jewelpassiveheaderright.png",
    keystonepassiveheaderleft: "ui/keystonepassiveheaderleft.png",
    keystonepassiveheadermiddle: "ui/keystonepassiveheadermiddle.png",
    keystonepassiveheaderright: "ui/keystonepassiveheaderright.png",
    masteryheaderallocatedleft: "ui/masteryheaderallocatedleft.png",
    masteryheaderallocatedmiddle: "ui/masteryheaderallocatedmiddle.png",
    masteryheaderallocatedright: "ui/masteryheaderallocatedright.png",
    masteryheaderunallocatedleft: "ui/masteryheaderunallocatedleft.png",
    masteryheaderunallocatedmiddle: "ui/masteryheaderunallocatedmiddle.png",
    masteryheaderunallocatedright: "ui/masteryheaderunallocatedright.png",
    normalpassiveheaderleft: "ui/normalpassiveheaderleft.png",
    normalpassiveheadermiddle: "ui/normalpassiveheadermiddle.png",
    normalpassiveheaderright: "ui/normalpassiveheaderright.png",
    notablepassiveheaderleft: "ui/notablepassiveheaderleft.png",
    notablepassiveheadermiddle: "ui/notablepassiveheadermiddle.png",
    notablepassiveheaderright: "ui/notablepassiveheaderright.png",
    shapericon: "ui/shapericon.png",
  },
  upstream_commit: "abc123",
};

const POE2_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: {
    blood_mage: "ascendants/blood_mage.png",
    smith_of_kitava: "ascendants/smith_of_kitava.png",
    witch: "ascendants/witch.png",
  },
  extra_images: [],
  game: "poe2",
  gem_backgrounds: {
    ArcPlayer: { h: 92, sheet: "gems/gem-backgrounds.png", w: 174, x: 174, y: 0 },
    BoneshatterPlayer: { h: 92, sheet: "gems/gem-backgrounds.png", w: 174, x: 0, y: 92 },
  },
  gem_icons: {
    "Art/2DArt/SkillIcons/BruteBoneshatter.dds": makeRect("gems/gem-icons_64_64.png", 64),
    "Art/2DArt/SkillIcons/SorceressArc.dds": makeRect("gems/gem-icons_64_64.png", 128),
    "Art/2DArt/SkillIcons/iconarc.dds": makeRect("gems/gem-icons_64_64.png", 192),
    "Art/2DArt/SkillIcons/spark.dds": makeRect("gems/gem-icons_64_64.png", 256),
    "Art/2DItems/Gems/New/NewSupport/DangerousResolveSupportGem.dds": makeRect(
      "gems/gem-icons_108_108.png",
      0,
      108,
    ),
    SupportBrutality: makeRect("gems/gem-icons_64_64.png", 320),
  },
  tree_sprites: {
    oils: {
      Ire: makeRect("tree/oils_108_108.png", 108, 108),
      Paranoia: makeRect("tree/oils_108_108.png", 216, 108),
    },
  },
  tree_version: "0_5",
  ui_icons: {
    fractureditemsymbol: "ui/fractureditemsymbol.png",
    notablepassiveheaderleft: "ui/notablepassiveheaderleft.png",
    notablepassiveheadermiddle: "ui/notablepassiveheadermiddle.png",
    notablepassiveheaderright: "ui/notablepassiveheaderright.png",
    runicitemsheaderrareleft: "ui/runicitemsheaderrareleft.png",
    runicitemsheaderraremiddle: "ui/runicitemsheaderraremiddle.png",
    runicitemsheaderrareright: "ui/runicitemsheaderrareright.png",
    vaalitemicon: "ui/vaalitemicon.png",
  },
  upstream_commit: "def456",
};

function makeNode(overrides: Partial<TreeNodeView>): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    id: 1,
    kind: "normal",
    mastery_effects: [],
    name: "Test Node",
    stats: [],
    x: 0,
    y: 0,
    ...overrides,
  };
}

describe("slot icon resolution", () => {
  it("maps standard armour, ring, flask, charm, and jewel slots", () => {
    expect(resolveSlotIconUrl("poe1", POE1_MANIFEST, { slot: "Helmet" })).toContain(
      "icon_helmet.png",
    );
    expect(resolveSlotIconUrl("poe1", POE1_MANIFEST, { slot: "Ring 1" })).toContain(
      "icon_ring_left.png",
    );
    expect(resolveSlotIconUrl("poe1", POE1_MANIFEST, { slot: "Ring 3" })).toContain(
      "icon_ring_right.png",
    );
    expect(resolveSlotIconUrl("poe1", POE1_MANIFEST, { slot: "Jewel" })).toContain(
      "icon_jewel.png",
    );
    expect(resolveSlotIconCandidates("Charm 1")).toStrictEqual(["icon_flask"]);
  });

  it("detects bow, quiver, and shield bases in weapon slots", () => {
    expect(
      resolveSlotIconUrl("poe1", POE1_MANIFEST, {
        item: { raw: "Rarity: RARE\nDoom Wind\nThicket Bow" },
        slot: "Weapon 1",
      }),
    ).toContain("icon_bow.png");
    expect(
      resolveSlotIconUrl("poe1", POE1_MANIFEST, {
        item: { raw: "Rarity: RARE\nViper Arrow\nBroadhead Arrow Quiver" },
        slot: "Weapon 2",
      }),
    ).toContain("icon_quiver.png");
    expect(
      resolveSlotIconUrl("poe1", POE1_MANIFEST, {
        item: { raw: "Rarity: UNIQUE\nAegis Aurora\nChampion Kite Shield" },
        slot: "Weapon 2",
      }),
    ).toContain("icon_shield.png");
    expect(
      resolveSlotIconUrl("poe1", POE1_MANIFEST, {
        item: { raw: "Rarity: RARE\nSwap Buckler\nLacquered Buckler" },
        slot: "Weapon 2 Swap",
      }),
    ).toContain("icon_shield_swap.png");
    expect(resolveSlotIconUrl("poe1", undefined, { slot: "Helmet" })).toBeUndefined();
  });
});

describe("oil and portrait resolution", () => {
  it("resolves PoE 1 oil ONGs and PoE 2 distilled emotion sprites", () => {
    expect(resolveOilArt("poe1", POE1_MANIFEST, "Clear Oil")).toStrictEqual({
      kind: "image",
      url: "pobrs-asset://localhost/poe1/ui/oils/ClearOil.png",
    });
    expect(resolveOilArt("poe1", POE1_MANIFEST, "GoldenOil")).toStrictEqual({
      kind: "image",
      url: "pobrs-asset://localhost/poe1/ui/oils/GoldenOil.png",
    });
    expect(resolveOilArt("poe2", POE2_MANIFEST, "Distilled Ire")).toStrictEqual({
      kind: "sprite",
      rect: POE2_MANIFEST.tree_sprites["oils"]?.["Ire"],
    });
    expect(resolveOilArt("poe2", POE2_MANIFEST, "Paranoia")).toStrictEqual({
      kind: "sprite",
      rect: POE2_MANIFEST.tree_sprites["oils"]?.["Paranoia"],
    });
    expect(resolveOilArt("poe1", undefined, "Golden Oil")).toBeUndefined();
  });

  it("resolves PoE 1 and PoE 2 ascendancy portraits with base-class fallback", () => {
    expect(
      resolvePortraitUrl("poe1", POE1_MANIFEST, {
        ascendClassName: "Juggernaut",
        className: "Marauder",
      }),
    ).toContain("/poe1/ascendants/juggernaut.jpeg");
    expect(
      resolvePortraitUrl("poe1", POE1_MANIFEST, { ascendClassName: "None", className: "Marauder" }),
    ).toContain("/poe1/ascendants/marauder.jpeg");
    expect(
      resolvePortraitUrl("poe2", POE2_MANIFEST, {
        ascendClassName: "Blood Mage",
        className: "Witch",
      }),
    ).toContain("/poe2/ascendants/blood_mage.png");
    expect(
      resolvePortraitUrl("poe2", POE2_MANIFEST, {
        ascendClassName: "Smith of Kitava",
        className: "Warrior",
      }),
    ).toContain("/poe2/ascendants/smith_of_kitava.png");
    expect(
      resolvePortraitUrl("poe2", POE2_MANIFEST, { ascendClassName: null, className: "Witch" }),
    ).toContain("/poe2/ascendants/witch.png");
  });
});

describe("passive header, item art, and PoE 2 gem resolution", () => {
  it("maps passive node kinds and mastery allocation state", () => {
    expect(resolvePassiveHeaderKeys(POE1_MANIFEST, makeNode({ kind: "keystone" }))?.left).toBe(
      "keystonepassiveheaderleft",
    );
    expect(resolvePassiveHeaderKeys(POE1_MANIFEST, makeNode({ kind: "socket" }))?.left).toBe(
      "jewelpassiveheaderleft",
    );
    expect(
      resolvePassiveHeaderKeys(
        POE1_MANIFEST,
        makeNode({ ascendancy: true, ascendancy_name: "Juggernaut", kind: "notable" }),
      )?.left,
    ).toBe("ascendancypassiveheaderleft");
    expect(resolvePassiveHeaderKeys(POE1_MANIFEST, makeNode({ kind: "mastery" }), true)?.left).toBe(
      "masteryheaderallocatedleft",
    );
    expect(
      resolvePassiveHeaderKeys(POE2_MANIFEST, makeNode({ kind: "mastery" }), false)?.left,
    ).toBe("notablepassiveheaderleft");
  });

  it("maps item rarity headers, PoE 2 runic headers, and flanking badges", () => {
    expect(
      resolveItemHeaderArt(POE2_MANIFEST, { isRunic: true, rarity: "RARE" }).headerKeys.left,
    ).toBe("runicitemsheaderrareleft");
    const single = resolveItemFlankingBadges("poe1", POE1_MANIFEST, ["Shaper"]);
    expect(single.rightUrl).toBe(single.leftUrl);
    const dual = resolveItemFlankingBadges("poe1", POE1_MANIFEST, ["Shaper", "Elder"]);
    expect(dual.rightUrl).toContain("eldericon.png");
    const poe2 = resolveItemFlankingBadges("poe2", POE2_MANIFEST, ["Fractured", "Corrupted"]);
    expect([poe2.leftUrl, poe2.rightUrl]).toStrictEqual([
      "pobrs-asset://localhost/poe2/ui/fractureditemsymbol.png",
      "pobrs-asset://localhost/poe2/ui/vaalitemicon.png",
    ]);
  });

  it("resolves PoE 2 gem icons by skill_id, class-prefixed .dds, and support tier names", () => {
    expect(resolveGemIcon(POE2_MANIFEST, "Arc", "ArcPlayer")).toStrictEqual(
      POE2_MANIFEST.gem_icons["Art/2DArt/SkillIcons/SorceressArc.dds"],
    );
    expect(resolveGemIcon(POE2_MANIFEST, "Boneshatter")).toStrictEqual(
      POE2_MANIFEST.gem_icons["Art/2DArt/SkillIcons/BruteBoneshatter.dds"],
    );
    expect(resolveGemIcon(POE2_MANIFEST, "Dangerous Resolve II")).toStrictEqual(
      POE2_MANIFEST.gem_icons["Art/2DItems/Gems/New/NewSupport/DangerousResolveSupportGem.dds"],
    );
    expect(resolveGemIcon(POE2_MANIFEST, "Brutality", "SupportBrutality")).toStrictEqual(
      POE2_MANIFEST.gem_icons["SupportBrutality"],
    );
    expect(resolveGemBackground(POE2_MANIFEST, "Arc", "ArcPlayer")).toStrictEqual(
      POE2_MANIFEST.gem_backgrounds["ArcPlayer"],
    );
  });
});
