// Test fixtures mirror Rust SpriteRect keys (`w`, `h`) and JSON null payloads.
/* oxlint-disable eslint/id-length, eslint/no-magic-numbers, unicorn/no-null */

import type { ExtraTreeImage, GameAssetManifest, SpriteRect, TreeVersionArt } from "../../types";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Invoke } from "../../ipc-commands";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";
import { parseGameAssetManifest } from ".";

const COMMAND = "get_game_asset_manifest";

const VALID_RECT: SpriteRect = {
  h: 64,
  orig_h: 128,
  orig_w: 128,
  sheet: "tree/skills-0.jpg",
  w: 64,
  x: 10,
  y: 20,
};

const VALID_EXTRA: ExtraTreeImage = {
  image: "Art/2DArt/UIImages/InGame/Marauder.png",
  x: 120.5,
  y: -300.25,
};

const VALID_TREE: TreeVersionArt = {
  connection_art: {},
  extra_images: [VALID_EXTRA],
  images: {},
  sprites: { normalActive: { "Art/2DArt/SkillIcons/passives/life.png": VALID_RECT } },
};

const VALID_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: { juggernaut: "portraits/juggernaut.webp" },
  export_hash: "export-sha256-abc",
  game: "poe1",
  gem_backgrounds: { ArcPlayer: { h: 48, sheet: "gems/bg-0.webp", w: 48, x: 0, y: 0 } },
  gem_icons: { ArcPlayer: { h: 32, sheet: "gems/icons-0.png", w: 32, x: 32, y: 0 } },
  skill_icons: { ArcPlayer: "Art/2DArt/SkillIcons/SorceressArc.dds" },
  trees: { "3_30": VALID_TREE },
  ui_icons: { life_orb: "ui/life_orb.png" },
  upstream_commit: "abc123",
};

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe(parseGameAssetManifest, () => {
  it("accepts null and undefined as absent manifests", () => {
    expect(parseGameAssetManifest(null, COMMAND)).toBeUndefined();
    expect(parseGameAssetManifest(undefined, COMMAND)).toBeUndefined();
  });

  it("parses a complete manifest and applies defaults for omitted optional collections", () => {
    expect(parseGameAssetManifest(VALID_MANIFEST, COMMAND)).toStrictEqual(VALID_MANIFEST);

    const minimal = {
      ascendancy_portraits: {},
      game: "poe2",
      trees: {
        "0_5": {
          connection_art: { default: "Character" },
          extra_images: [],
          images: { CharacterOrbit1Active: "tree/0_5/orbits/a.png" },
          sprites: {
            skills: { "icon.dds": { h: 32, sheet: "tree/arrays/s.png", w: 32, x: 0, y: 0 } },
          },
        },
        "1_0": { connection_art: {}, extra_images: [], images: {}, sprites: {} },
      },
      ui_icons: {},
      upstream_commit: "def456",
    };
    expect(parseGameAssetManifest(minimal, COMMAND)).toStrictEqual({
      ...minimal,
      gem_backgrounds: {},
      gem_icons: {},
      skill_icons: {},
    });
  });

  it("rejects negative, fractional, or unsafe SpriteRect coordinates", () => {
    for (const badRect of [
      { ...VALID_RECT, x: -1 },
      { ...VALID_RECT, y: 1.5 },
      { ...VALID_RECT, w: Number.MAX_SAFE_INTEGER + 1 },
      { ...VALID_RECT, orig_w: -4 },
      { ...VALID_RECT, orig_h: 2.25 },
    ]) {
      const payload = {
        ...VALID_MANIFEST,
        trees: { "3_30": { ...VALID_TREE, sprites: { normalActive: { icon: badRect } } } },
      };
      expect(() => parseGameAssetManifest(payload, COMMAND)).toThrow("non-negative safe integer");
    }
  });

  it("rejects invalid game, map entries, and non-finite extra image coordinates", () => {
    expect(() => parseGameAssetManifest({ ...VALID_MANIFEST, game: "poe3" }, COMMAND)).toThrow(
      "expected 'game'",
    );
    expect(() => parseGameAssetManifest({ ...VALID_MANIFEST, export_hash: 123 }, COMMAND)).toThrow(
      "expected 'export_hash'",
    );
    expect(() =>
      parseGameAssetManifest({ ...VALID_MANIFEST, ui_icons: { bad: 42 } }, COMMAND),
    ).toThrow("expected 'ui_icons.bad'");
    expect(() =>
      parseGameAssetManifest({ ...VALID_MANIFEST, skill_icons: { ArcPlayer: 42 } }, COMMAND),
    ).toThrow("expected 'skill_icons.ArcPlayer'");
    expect(() =>
      parseGameAssetManifest(
        {
          ...VALID_MANIFEST,
          trees: {
            "3_30": { ...VALID_TREE, extra_images: [{ image: "a.png", x: Number.NaN, y: 0 }] },
          },
        },
        COMMAND,
      ),
    ).toThrow("expected 'x'");
  });

  it("rejects a tree version without its art fields", () => {
    expect(() =>
      parseGameAssetManifest({ ...VALID_MANIFEST, trees: { "3_30": { sprites: {} } } }, COMMAND),
    ).toThrow("connection_art");
    expect(() => parseGameAssetManifest({ ...VALID_MANIFEST, trees: [] }, COMMAND)).toThrow(
      "trees",
    );
  });

  it("forwards get_game_asset_manifest through the Tauri client", async () => {
    const invoke = vi.fn<Invoke>();
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    invoke.mockResolvedValueOnce(VALID_MANIFEST);
    await expect(client.getGameAssetManifest("poe1")).resolves.toStrictEqual(VALID_MANIFEST);
    expect(invoke).toHaveBeenCalledWith("get_game_asset_manifest", { game: "poe1" });

    invoke.mockResolvedValueOnce(null);
    await expect(client.getGameAssetManifest("poe2")).resolves.toBeUndefined();
    expect(invoke).toHaveBeenLastCalledWith("get_game_asset_manifest", { game: "poe2" });
  });

  it("returns undefined for getGameAssetManifest in the mock backend", async () => {
    const mock = createMockClient();
    await expect(mock.getGameAssetManifest("poe1")).resolves.toBeUndefined();
  });
});
