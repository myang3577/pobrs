// Node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { connectionArt, orbitConnectorAsset, straightConnectorAsset } from "./connector-art";
import { describe, expect, it } from "vitest";
import { loadedSprites, manifestOf, poe2Sprites, treeNode } from "../sprite-fixtures";

const PLANNED = treeNode(1, { connection_art: "CharacterPlanned" });
const PLAIN = treeNode(2);
const ASCENDANCY = treeNode(3, { ascendancy: true, ascendancy_name: "Lich" });

const SPRITES = loadedSprites({
  ...manifestOf("poe2", poe2Sprites()),
  ui_icons: {
    CharacterLineConnectorNormal: "tree/orbits/Character_orbit_normal0.png",
    CharacterPlannedLineConnectorActive:
      "tree/orbits/CharacterPlanned_orbit_intermediateactive0.png",
    CharacterPlannedOrbit3Normal: "tree/orbits/CharacterPlanned_orbit_normal3.png",
  },
});

describe(connectionArt, () => {
  it("uses the art of an end node before the art of the tree, as upstream", () => {
    const treeArt = SPRITES.art.connection_art;
    expect(connectionArt(PLANNED, PLAIN, treeArt)).toBe("CharacterPlanned");
    expect(connectionArt(PLAIN, PLANNED, treeArt)).toBe("CharacterPlanned");
    expect(connectionArt(PLAIN, PLAIN, treeArt)).toBe("Character");
    expect(connectionArt(ASCENDANCY, ASCENDANCY, treeArt)).toBe("CharacterAscendancy");
    // The 0.3 tree has no connector art name prefix.
    const tree03 = { ascendancy: "", default: "" };
    expect(connectionArt(ASCENDANCY, PLAIN, tree03)).toBe("");
  });
});

describe("poE 2 connector art names", () => {
  it("finds the straight and orbit sprites of the connector art", () => {
    expect(straightConnectorAsset(SPRITES, "Active", "CharacterPlanned")?.image.src).toBe(
      "tree/orbits/CharacterPlanned_orbit_intermediateactive0.png",
    );
    expect(
      orbitConnectorAsset(SPRITES, { art: "CharacterPlanned", orbit: 3, state: "Normal" })?.image
        .src,
    ).toBe("tree/orbits/CharacterPlanned_orbit_normal3.png");
    expect(straightConnectorAsset(SPRITES, "Normal", "CharacterPlanned")).toBeUndefined();
  });
});
