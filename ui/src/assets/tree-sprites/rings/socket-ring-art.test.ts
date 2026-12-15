// Sprite sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Sprite rectangles use the `w` and `h` names of the Rust JSON contract.
/* oxlint-disable eslint/id-length */

// Ring art holds canvas images, which are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The fake images of the fixtures have only a `src`.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import type { GameAssetManifest, SpriteRect } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { loadedSprites, manifestOf } from "../sprite-fixtures";
import type { SocketRingArt } from "./socket-ring-art";
import type { TreeSprites } from "../sprite-art";
import { socketRingArt } from "./socket-ring-art";

const POE2_RINGS = "art/textures/interface/2d/2dart/uiimages/ingame/";

function poe1Manifest(): GameAssetManifest {
  const base = manifestOf("poe1", {});
  const rings: Record<string, string> = {};
  for (const name of ["EternalEmpire", "Kalguuran", "Karui", "Maraketh", "Templar", "Vaal"]) {
    for (const index of [1, 2]) {
      const key = `PassiveSkillScreen${name}JewelCircle${index}`;
      rings[key] = `ui/tree/${key}.png`;
    }
  }
  return { ...base, ui_icons: { ...base.ui_icons, ...rings } };
}

function ringRect(sheet: string, size: number): SpriteRect {
  return { h: size, sheet, w: size, x: 4, y: 8 };
}

function poe2Manifest(): GameAssetManifest {
  return manifestOf("poe2", {
    legion: {
      [`${POE2_RINGS}abyss/abysspassiveskillscreenjewelcircle1.dds`]: ringRect(
        "tree/arrays/legion_1032_1032.png",
        1023,
      ),
      [`${POE2_RINGS}passiveskillscreenkalguuranjewelcircle1.dds`]: ringRect(
        "tree/arrays/legion_572_572_0.png",
        562,
      ),
      [`${POE2_RINGS}passiveskillscreenkalguuranjewelcircle2.dds`]: ringRect(
        "tree/arrays/legion_572_572_1.png",
        562,
      ),
    },
  });
}

/** The sources of the two rings, or the kind of art. */
function ringSources(art: SocketRingArt): readonly unknown[] | string {
  if (art.kind !== "conqueror") {
    return art.kind;
  }
  return [art.first, art.second].map((ring) => [
    (ring.image as { readonly src?: string }).src,
    ring.rect?.w,
  ]);
}

function artOf(sprites: TreeSprites, text?: string): readonly unknown[] | string {
  return ringSources(socketRingArt(sprites, text));
}

describe(socketRingArt, () => {
  it("draws the PoE 1 conqueror rings of a timeless jewel by its title", () => {
    const sprites = loadedSprites(poe1Manifest());
    const cases: readonly (readonly [string, string])[] = [
      ["Brutal Restraint", "Maraketh"],
      ["Elegant Hubris", "EternalEmpire"],
      ["Glorious Vanity", "Vaal"],
      ["Lethal Pride", "Karui"],
      ["Militant Faith", "Templar"],
      ["Heroic Tragedy", "Kalguuran"],
    ];
    for (const [title, name] of cases) {
      expect(artOf(sprites, `${title}\nRarity: UNIQUE\n${title}\nTimeless Jewel`)).toStrictEqual([
        [`ui/tree/PassiveSkillScreen${name}JewelCircle1.png`, undefined],
        [`ui/tree/PassiveSkillScreen${name}JewelCircle2.png`, undefined],
      ]);
    }
  });

  it("keeps the shaded rings for other jewels and draws none for a PoE 1 Abyss conqueror", () => {
    const sprites = loadedSprites(poe1Manifest());

    expect(artOf(sprites, "Cobalt Jewel\nRarity: RARE")).toBe("shaded");
    expect(artOf(sprites)).toBe("shaded");
    // The title must start with the jewel name, as upstream `title:match("^Lethal Pride")`.
    expect(artOf(sprites, "Not Lethal Pride\nTimeless Jewel")).toBe("shaded");
    const abyss = "Some Jewel\nSubjugating 50 souls in the thrall of Kurgal";

    expect(artOf(sprites, abyss)).toBe("none");
  });

  it("draws no art while a conqueror ring loads, and shaded rings without it in the manifest", () => {
    const text = "Militant Faith\nTimeless Jewel";
    const pending = new Set(["ui/tree/PassiveSkillScreenTemplarJewelCircle2.png"]);
    const loading = loadedSprites(poe1Manifest(), pending);
    const withoutRings = loadedSprites(manifestOf("poe1", {}));

    expect(artOf(loading, text)).toBe("none");
    expect(artOf(withoutRings, text)).toBe("shaded");
  });

  it("draws the PoE 2 legion rings by conqueror type, with `kalguur` as `kalguuran`", () => {
    const sprites = loadedSprites(poe2Manifest());
    const kalguur = "Heroic Tragedy\nRemembrancing 3000 songworthy deeds by the line of Medved";

    expect(artOf(sprites, kalguur)).toStrictEqual([
      ["tree/arrays/legion_572_572_0.png", 562],
      ["tree/arrays/legion_572_572_1.png", 562],
    ]);
  });

  it("draws the one PoE 2 Abyss ring twice", () => {
    const sprites = loadedSprites(poe2Manifest());
    const abyss = "Undying Hate\nGlorifying the defilement of 2000 souls in tribute to Ulaman";

    expect(artOf(sprites, abyss)).toStrictEqual([
      ["tree/arrays/legion_1032_1032.png", 1023],
      ["tree/arrays/legion_1032_1032.png", 1023],
    ]);
  });

  it("keeps the shaded rings of a PoE 2 tree without legion art, as 1.0", () => {
    const sprites = loadedSprites(manifestOf("poe2", {}));
    const kalguur = "Heroic Tragedy\nRemembrancing 3000 songworthy deeds by the line of Vorana";
    const withRings = loadedSprites(poe2Manifest());

    expect(artOf(sprites, kalguur)).toBe("shaded");
    expect(artOf(withRings, "Grand Spectrum\nRuby")).toBe("shaded");
  });
});
