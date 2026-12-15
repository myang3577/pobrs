// Test fixtures mirror Rust SpriteRect fields (`x`, `y`, `w`, `h`).
/* oxlint-disable eslint/id-length */

import type { GameAssetManifest, SpriteRect } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import type { AssetManifestContextValue } from "./asset-context-state";
import { resolveOilArt } from "./oil-art";

const IRE: SpriteRect = { h: 108, sheet: "tree/arrays/oils_108_108.png", w: 108, x: 108, y: 0 };

function manifest(game: GameAssetManifest["game"]): GameAssetManifest {
  return {
    ascendancy_portraits: {},
    game,
    gem_backgrounds: {},
    gem_icons: {},
    trees: {
      "0_5": { connection_art: {}, extra_images: [], images: {}, sprites: { oils: { Ire: IRE } } },
      "1_0": { connection_art: {}, extra_images: [], images: {}, sprites: {} },
    },
    ui_icons: { ClearOil: "ui/oils/ClearOil.png", GoldenOil: "ui/oils/GoldenOil.png" },
    upstream_commit: "abc123",
  };
}

const POE1: AssetManifestContextValue = { game: "poe1", manifest: manifest("poe1") };
const POE2_0_5: AssetManifestContextValue = {
  game: "poe2",
  manifest: manifest("poe2"),
  treeVersion: "0_5",
};

describe(resolveOilArt, () => {
  it("resolves PoE 1 oil images by name", () => {
    expect(resolveOilArt(POE1, "Clear Oil")).toStrictEqual({
      kind: "image",
      url: "pobrs-asset://localhost/poe1/ui/oils/ClearOil.png?v=abc123",
    });
    expect(resolveOilArt(POE1, "GoldenOil")).toStrictEqual({
      kind: "image",
      url: "pobrs-asset://localhost/poe1/ui/oils/GoldenOil.png?v=abc123",
    });
    expect(resolveOilArt({ game: "poe1", manifest: undefined }, "Golden Oil")).toBeUndefined();
  });

  it("resolves PoE 2 Distilled Emotion art from the tree version of the build", () => {
    expect(resolveOilArt(POE2_0_5, "Distilled Ire")).toStrictEqual({ kind: "sprite", rect: IRE });
    expect(resolveOilArt(POE2_0_5, "ire")).toStrictEqual({ kind: "sprite", rect: IRE });
    // Upstream loads the art from the tree of the build. The 1.0 tree has none.
    expect(resolveOilArt({ ...POE2_0_5, treeVersion: "1_0" }, "Ire")).toBeUndefined();
    expect(resolveOilArt({ ...POE2_0_5, treeVersion: undefined }, "Ire")).toBeUndefined();
  });
});
