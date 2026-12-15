// Test fixtures: the art of tree versions, and a `PoE` 2 tree before 1.0.

// Sprite sizes read clearer as literals, and the image positions mirror the Rust fields `x`, `y`.
/* oxlint-disable eslint/id-length, eslint/no-magic-numbers */

import type { Game, GameAssetManifest, SpriteRect, TreeVersionArt } from "../../backend/types";
import type { TreeSpriteMap } from "../../backend/types/assets";

/** The tree version of the fixture manifests of each game. */
const FIXTURE_TREE_VERSION: Readonly<Record<Game, string>> = { poe1: "3_30", poe2: "1_0" };

/** The connector art prefixes of the fixture trees of each game. */
const CONNECTION_ART: Readonly<Record<Game, Readonly<Record<string, string>>>> = {
  poe1: {},
  poe2: { ascendancy: "CharacterAscendancy", default: "Character" },
};

/** The art of one tree version with `sprites`. */
function versionArtOf(game: Game, sprites: TreeSpriteMap): TreeVersionArt {
  return {
    connection_art: CONNECTION_ART[game],
    extra_images: [{ image: "Art/2DArt/BaseClassIllustrations/Str.png", x: -4560, y: 292 }],
    images: {},
    sprites,
  };
}

function arrayRect(sheet: string, size: number): SpriteRect {
  return { h: size, sheet: `tree/arrays/${sheet}`, w: size, x: 0, y: 0 };
}

/**
 * Sprite keys of an upstream `PoE` 2 `0_5/tree.lua` (`ddsCoords`), as the exporter sorts them into
 * the categories of the 1.0 sheets.
 */
function poe2DdsSprites(): TreeSpriteMap {
  const icon = "Art/2DArt/SkillIcons/passives/LightningDamagenode.dds";
  return {
    ascendancyBackground: { ClassesRanger: arrayRect("ascendancy-background.png", 375) },
    frame: {
      "Abyssal LichFrameSmallAllocated": arrayRect("group-background_168_172.png", 168),
      AscendancyMiddle: arrayRect("group-background_100_100.png", 100),
      JewelFrameAllocated: arrayRect("group-background_160_164.png", 160),
      NotableFrameUnallocated: arrayRect("group-background_160_164.png", 160),
      PSSkillFrameActive: arrayRect("group-background_112_112.png", 102),
    },
    groupBackground: { BGTree: arrayRect("ascendancy-background_4008_4008.png", 1002) },
    jewelSockets: {
      Ruby: arrayRect("jewel-sockets_160_164.png", 160),
      "Time-Lost Ruby": arrayRect("jewel-sockets_160_164.png", 160),
      "Undying Hate": arrayRect("jewel-sockets_160_164.png", 160),
    },
    masteryActiveEffect: { "Art/MasteryLightningPattern": arrayRect("mastery.png", 392) },
    oils: { Fear: arrayRect("oils_108_108.png", 108) },
    skills: { [icon]: arrayRect("skills_64_64.png", 64) },
    skillsDisabled: { [icon]: arrayRect("skills_64_64-disabled.png", 64) },
  };
}

/** `manifest` with the art of the `PoE` 2 tree `0_5` of [`poe2DdsSprites`]. */
function withPoe2Tree05(manifest: GameAssetManifest): GameAssetManifest {
  return {
    ...manifest,
    trees: { ...manifest.trees, "0_5": versionArtOf("poe2", poe2DdsSprites()) },
  };
}

export { FIXTURE_TREE_VERSION, poe2DdsSprites, versionArtOf, withPoe2Tree05 };
