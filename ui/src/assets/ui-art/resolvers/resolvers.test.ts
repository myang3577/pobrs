// Test fixtures mirror Rust SpriteRect fields (`x`, `y`, `w`, `h`) and Option::None `null`.
/* oxlint-disable eslint/id-length, eslint/max-lines, eslint/max-statements */
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null, vitest/max-expects */

import type { GameAssetManifest, SpriteRect, TreeNodeView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { resolveGemBackground, resolveGemIcon } from "./gem-art";
import { resolveItemFlankingBadges, resolveItemHeaderArt } from "./item-art";
import { resolveSlotIconCandidates, resolveSlotIconUrl } from "./slot-art";
import type { AssetManifestContextValue } from "./asset-context-state";
import { resolveOilArt } from "./oil-art";
import { resolvePassiveHeaderKeys } from "./passive-header-art";
import { resolvePortraitUrl } from "./portrait-art";

function makeRect(sheet: string, left: number, size = 64): SpriteRect {
  return { h: size, sheet, w: size, x: left, y: 0 };
}

function sliceSet(prefix: string): Readonly<Record<string, string>> {
  return {
    [`${prefix}left`]: `ui/${prefix}left.png`,
    [`${prefix}middle`]: `ui/${prefix}middle.png`,
    [`${prefix}right`]: `ui/${prefix}right.png`,
  };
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
    ...sliceSet("ascendancypassiveheader"),
    ...sliceSet("jewelpassiveheader"),
    ...sliceSet("keystonepassiveheader"),
    ...sliceSet("masteryheaderallocated"),
    ...sliceSet("masteryheaderunallocated"),
    ...sliceSet("normalpassiveheader"),
    ...sliceSet("notablepassiveheader"),
    ClearOil: "ui/oils/ClearOil.png",
    GoldenOil: "ui/oils/GoldenOil.png",
    breachicon: "ui/breachicon.png",
    eatericon: "ui/eatericon.png",
    eldericon: "ui/eldericon.png",
    exarchicon: "ui/exarchicon.png",
    experimentedicon: "ui/experimentedicon.png",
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
    memoryicon: "ui/memoryicon.png",
    shapericon: "ui/shapericon.png",
    synthesisicon: "ui/synthesisicon.png",
    veiledicon: "ui/veiledicon.png",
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
    "Art/2DArt/SkillIcons/IceStrike.dds": makeRect("gems/gem-icons_64_64.png", 384),
    "Art/2DArt/SkillIcons/MonkIceStrike.dds": makeRect("gems/gem-icons_64_64.png", 448),
    "Art/2DArt/SkillIcons/SorceressArc.dds": makeRect("gems/gem-icons_64_64.png", 128),
    "Art/2DArt/SkillIcons/iconfireball.dds": makeRect("gems/gem-icons_64_64.png", 192),
    "Art/2DItems/Gems/New/NewSupport/DangerousResolveSupportGem.dds": makeRect(
      "gems/gem-icons_108_108.png",
      0,
      108,
    ),
    SupportBrutality: makeRect("gems/gem-icons_64_64.png", 320),
  },
  skill_icons: {
    ArcPlayer: "Art/2DArt/SkillIcons/SorceressArc.dds",
    BoneshatterPlayer: "Art/2DArt/SkillIcons/BruteBoneshatter.dds",
    IceStrikePlayer: "Art/2DArt/SkillIcons/MonkIceStrike.dds",
    SupportDangerousResolvePlayer: "Art/2DItems/Gems/New/NewSupport/DangerousResolveSupportGem.dds",
  },
  tree_sprites: {
    oils: {
      Ire: makeRect("tree/oils_108_108.png", 108, 108),
      Paranoia: makeRect("tree/oils_108_108.png", 216, 108),
    },
  },
  tree_version: "0_5",
  ui_icons: {
    ...sliceSet("notablepassiveheader"),
    ...sliceSet("oraclenotablepassiveheader"),
    ...sliceSet("runicitemsheaderrare"),
    fractureditemsymbol: "ui/fractureditemsymbol.png",
    vaalitemicon: "ui/vaalitemicon.png",
    veileditemsymbol: "ui/veileditemsymbol.png",
  },
  upstream_commit: "def456",
};

const POE1_ASSETS: AssetManifestContextValue = { game: "poe1", manifest: POE1_MANIFEST };
const POE2_ASSETS: AssetManifestContextValue = { game: "poe2", manifest: POE2_MANIFEST };
const NO_ASSETS: AssetManifestContextValue = { game: "poe1", manifest: undefined };

function makeNode(overrides: Partial<TreeNodeView>): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id: 1,
    kind: "normal",
    mastery_effects: [],
    name: "Test Node",
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x: 0,
    y: 0,
    ...overrides,
  };
}

describe("slot icon resolution", () => {
  it("maps standard armour, ring, flask, charm, and jewel slots", () => {
    expect(resolveSlotIconUrl(POE1_ASSETS, { slot: "Helmet" })).toContain(
      "icon_helmet.png?v=abc123",
    );
    expect(resolveSlotIconUrl(POE1_ASSETS, { slot: "Ring 1" })).toContain("icon_ring_left.png");
    expect(resolveSlotIconUrl(POE1_ASSETS, { slot: "Ring 3" })).toContain("icon_ring_right.png");
    expect(resolveSlotIconUrl(POE1_ASSETS, { slot: "Jewel" })).toContain("icon_jewel.png");
    expect(resolveSlotIconCandidates("Charm 1")).toStrictEqual(["icon_flask"]);
  });

  it("detects bow, quiver, and shield bases in weapon slots", () => {
    expect(
      resolveSlotIconUrl(POE1_ASSETS, {
        item: { raw: "Rarity: RARE\nDoom Wind\nThicket Bow" },
        slot: "Weapon 1",
      }),
    ).toContain("icon_bow.png");
    expect(
      resolveSlotIconUrl(POE1_ASSETS, {
        item: { raw: "Rarity: RARE\nViper Arrow\nBroadhead Arrow Quiver" },
        slot: "Weapon 2",
      }),
    ).toContain("icon_quiver.png");
    expect(
      resolveSlotIconUrl(POE1_ASSETS, {
        item: { raw: "Rarity: UNIQUE\nAegis Aurora\nChampion Kite Shield" },
        slot: "Weapon 2",
      }),
    ).toContain("icon_shield.png");
    expect(
      resolveSlotIconUrl(POE1_ASSETS, {
        item: { raw: "Rarity: RARE\nSwap Buckler\nLacquered Buckler" },
        slot: "Weapon 2 Swap",
      }),
    ).toContain("icon_shield_swap.png");
    expect(resolveSlotIconUrl(NO_ASSETS, { slot: "Helmet" })).toBeUndefined();
  });
});

describe("oil and portrait resolution", () => {
  it("resolves PoE 1 oil ONGs and PoE 2 distilled emotion sprites", () => {
    expect(resolveOilArt(POE1_ASSETS, "Clear Oil")).toStrictEqual({
      kind: "image",
      url: "pobrs-asset://localhost/poe1/ui/oils/ClearOil.png?v=abc123",
    });
    expect(resolveOilArt(POE1_ASSETS, "GoldenOil")).toStrictEqual({
      kind: "image",
      url: "pobrs-asset://localhost/poe1/ui/oils/GoldenOil.png?v=abc123",
    });
    expect(resolveOilArt(POE2_ASSETS, "Distilled Ire")).toStrictEqual({
      kind: "sprite",
      rect: POE2_MANIFEST.tree_sprites["oils"]?.["Ire"],
    });
    expect(resolveOilArt(POE2_ASSETS, "Paranoia")).toStrictEqual({
      kind: "sprite",
      rect: POE2_MANIFEST.tree_sprites["oils"]?.["Paranoia"],
    });
    expect(resolveOilArt(NO_ASSETS, "Golden Oil")).toBeUndefined();
  });

  it("resolves PoE 1 and PoE 2 ascendancy portraits with base-class fallback", () => {
    expect(
      resolvePortraitUrl(POE1_ASSETS, { ascendClassName: "Juggernaut", className: "Marauder" }),
    ).toBe("pobrs-asset://localhost/poe1/ascendants/juggernaut.jpeg?v=abc123");
    expect(
      resolvePortraitUrl(POE1_ASSETS, { ascendClassName: "None", className: "Marauder" }),
    ).toContain("/poe1/ascendants/marauder.jpeg");
    expect(
      resolvePortraitUrl(POE2_ASSETS, { ascendClassName: "Blood Mage", className: "Witch" }),
    ).toContain("/poe2/ascendants/blood_mage.png");
    expect(
      resolvePortraitUrl(POE2_ASSETS, {
        ascendClassName: "Smith of Kitava",
        className: "Warrior",
      }),
    ).toContain("/poe2/ascendants/smith_of_kitava.png");
    expect(
      resolvePortraitUrl(POE2_ASSETS, { ascendClassName: null, className: "Witch" }),
    ).toContain("/poe2/ascendants/witch.png");
  });
});

describe("passive header, item art, and PoE 2 gem resolution", () => {
  it("maps passive node kinds, heights, mastery state, and PoE 2 Oracle headers", () => {
    const keystone = resolvePassiveHeaderKeys(POE1_MANIFEST, makeNode({ kind: "keystone" }));
    expect([keystone?.left, keystone?.height]).toStrictEqual(["keystonepassiveheaderleft", 38]);
    expect(resolvePassiveHeaderKeys(POE1_MANIFEST, makeNode({ kind: "socket" }))?.left).toBe(
      "jewelpassiveheaderleft",
    );
    expect(
      resolvePassiveHeaderKeys(
        POE1_MANIFEST,
        makeNode({ ascendancy: true, ascendancy_name: "Juggernaut", kind: "notable" }),
      )?.left,
    ).toBe("ascendancypassiveheaderleft");
    expect(
      resolvePassiveHeaderKeys(POE1_MANIFEST, makeNode({ kind: "mastery" }), {
        allocatedMastery: true,
      })?.left,
    ).toBe("masteryheaderallocatedleft");
    expect(
      resolvePassiveHeaderKeys(POE2_MANIFEST, makeNode({ kind: "mastery" }), {
        allocatedMastery: false,
      })?.left,
    ).toBe("notablepassiveheaderleft");
    expect(
      resolvePassiveHeaderKeys(POE2_MANIFEST, makeNode({ kind: "notable" }), { oracle: true })
        ?.left,
    ).toBe("oraclenotablepassiveheaderleft");
  });

  it("maps item header heights, PoE 1 influence priority, and PoE 2 Desecrated/Mutated badges", () => {
    expect(resolveItemHeaderArt(POE1_MANIFEST, { rarity: "RARE" }).headerKeys.height).toBe(54);
    expect(resolveItemHeaderArt(POE1_MANIFEST, { rarity: "MAGIC" }).headerKeys.height).toBe(38);
    const poe2Runic = resolveItemHeaderArt(POE2_MANIFEST, { isRunic: true, rarity: "RARE" });
    expect([poe2Runic.headerKeys.left, poe2Runic.headerKeys.height]).toStrictEqual([
      "runicitemsheaderrareleft",
      58,
    ]);

    // PoE 1 priority: Exarch+Eater beats Fractured; Fractured beats Shaper; Synthesis is fallback.
    const pair = resolveItemFlankingBadges(POE1_ASSETS, [
      "Fractured",
      "Searing Exarch",
      "Eater of Worlds",
    ]);
    expect([pair.leftUrl, pair.rightUrl]).toStrictEqual([
      "pobrs-asset://localhost/poe1/ui/exarchicon.png?v=abc123",
      "pobrs-asset://localhost/poe1/ui/eatericon.png?v=abc123",
    ]);
    const fracShaper = resolveItemFlankingBadges(POE1_ASSETS, [
      "Synthesised",
      "Elder",
      "Shaper",
      "Fractured",
    ]);
    expect([fracShaper.leftUrl, fracShaper.rightUrl]).toStrictEqual([
      "pobrs-asset://localhost/poe1/ui/fracturedicon.png?v=abc123",
      "pobrs-asset://localhost/poe1/ui/shapericon.png?v=abc123",
    ]);
    const synthOnly = resolveItemFlankingBadges(POE1_ASSETS, ["Synthesised"]);
    expect(synthOnly.leftUrl).toContain("synthesisicon.png");
    expect(synthOnly.rightUrl).toBe(synthOnly.leftUrl);

    // PoE 2: only Desecrated and Mutated show badges; Corrupted and Fractured do not.
    expect(resolveItemFlankingBadges(POE2_ASSETS, ["Fractured", "Corrupted"])).toStrictEqual({
      leftUrl: undefined,
      rightUrl: undefined,
    });
    const poe2 = resolveItemFlankingBadges(POE2_ASSETS, ["Mutated", "Desecrated"]);
    expect([poe2.leftUrl, poe2.rightUrl]).toStrictEqual([
      "pobrs-asset://localhost/poe2/ui/veileditemsymbol.png?v=def456",
      "pobrs-asset://localhost/poe2/ui/vaalitemicon.png?v=def456",
    ]);
  });

  it("resolves PoE 2 gem icons via skill_icons first and rejects fuzzy wrong-icon matches", () => {
    expect(resolveGemIcon(POE2_MANIFEST, "Arc", "ArcPlayer")).toStrictEqual(
      POE2_MANIFEST.gem_icons["Art/2DArt/SkillIcons/SorceressArc.dds"],
    );
    expect(resolveGemIcon(POE2_MANIFEST, "Ice Strike", "IceStrikePlayer")).toStrictEqual(
      POE2_MANIFEST.gem_icons["Art/2DArt/SkillIcons/MonkIceStrike.dds"],
    );
    expect(
      resolveGemIcon(POE2_MANIFEST, "Dangerous Resolve II", "SupportDangerousResolvePlayer"),
    ).toStrictEqual(
      POE2_MANIFEST.gem_icons["Art/2DItems/Gems/New/NewSupport/DangerousResolveSupportGem.dds"],
    );
    expect(resolveGemIcon(POE2_MANIFEST, "Brutality", "SupportBrutality")).toStrictEqual(
      POE2_MANIFEST.gem_icons["SupportBrutality"],
    );
    // Must not fuzzily match legacy `iconfireball.dds` or wrong basename `IceStrike.dds`.
    expect(resolveGemIcon(POE2_MANIFEST, "Fireball")).toBeUndefined();
    expect(resolveGemIcon(POE2_MANIFEST, "Ice Strike")).toBeUndefined();
    expect(resolveGemBackground(POE2_MANIFEST, "Arc", "ArcPlayer")).toStrictEqual(
      POE2_MANIFEST.gem_backgrounds["ArcPlayer"],
    );
  });
});
