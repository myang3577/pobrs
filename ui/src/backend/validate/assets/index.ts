// SpriteRect matches the Rust JSON contract field names `w` and `h`.
// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable eslint/id-length */

import type { ExtraTreeImage, GameAssetManifest, SpriteRect, TreeVersionArt } from "../../types";
import {
  expectArray,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseGameValue,
  parseStringMap,
} from "../primitives";
import type { TreeSpriteMap } from "../../types/assets";

type JsonObject = Readonly<Record<string, unknown>>;

interface FieldCtx {
  readonly command: string;
  readonly path: string;
}

const MIN_PIXEL_COORD = 0;

function expectSafeCount(obj: JsonObject, key: string, ctx: FieldCtx): number {
  const val = obj[key];
  if (typeof val !== "number" || !Number.isSafeInteger(val) || val < MIN_PIXEL_COORD) {
    throw invalidResponse(
      ctx.command,
      `expected '${ctx.path}.${key}' to be a non-negative safe integer`,
    );
  }
  return val;
}

function parseOptionalSafeCount(obj: JsonObject, key: string, ctx: FieldCtx): number | undefined {
  const val = obj[key];
  if (val === undefined || val === null) {
    return undefined;
  }
  if (typeof val !== "number" || !Number.isSafeInteger(val) || val < MIN_PIXEL_COORD) {
    throw invalidResponse(
      ctx.command,
      `expected '${ctx.path}.${key}' to be a non-negative safe integer`,
    );
  }
  return val;
}

function parseSpriteRect(value: unknown, command: string, path: string): SpriteRect {
  const obj = expectRecord(value, command, path);
  const ctx: FieldCtx = { command, path };
  const origW = parseOptionalSafeCount(obj, "orig_w", ctx);
  const origH = parseOptionalSafeCount(obj, "orig_h", ctx);
  return {
    h: expectSafeCount(obj, "h", ctx),
    ...(origH !== undefined && { orig_h: origH }),
    ...(origW !== undefined && { orig_w: origW }),
    sheet: expectString(obj, "sheet", command),
    w: expectSafeCount(obj, "w", ctx),
    x: expectSafeCount(obj, "x", ctx),
    y: expectSafeCount(obj, "y", ctx),
  };
}

function parseSpriteRectMap(
  value: unknown,
  command: string,
  path: string,
): Readonly<Record<string, SpriteRect>> {
  const record = expectRecord(value, command, path);
  const result: Record<string, SpriteRect> = {};
  for (const [key, entry] of Object.entries(record)) {
    result[key] = parseSpriteRect(entry, command, `${path}.${key}`);
  }
  return result;
}

function parseOptionalSpriteRectMap(
  obj: JsonObject,
  key: string,
  command: string,
): Readonly<Record<string, SpriteRect>> {
  if (obj[key] === undefined) {
    return {};
  }
  return parseSpriteRectMap(obj[key], command, key);
}

function parseOptionalStringMap(
  obj: JsonObject,
  key: string,
  command: string,
): Readonly<Record<string, string>> {
  if (obj[key] === undefined || obj[key] === null) {
    return {};
  }
  return parseStringMap(obj, key, command);
}

function parseTreeSprites(value: unknown, command: string, path: string): TreeSpriteMap {
  const record = expectRecord(value, command, path);
  const result: Record<string, Readonly<Record<string, SpriteRect>>> = {};
  for (const [category, entries] of Object.entries(record)) {
    result[category] = parseSpriteRectMap(entries, command, `${path}.${category}`);
  }
  return result;
}

function parseExtraImages(
  obj: JsonObject,
  command: string,
  path: string,
): readonly ExtraTreeImage[] {
  return expectArray(obj, "extra_images", command).map((entry, idx) => {
    const item = expectRecord(entry, command, `${path}.extra_images[${idx}]`);
    return {
      image: expectString(item, "image", command),
      x: expectNumber(item, "x", command),
      y: expectNumber(item, "y", command),
    };
  });
}

function parseTreeVersionArt(value: unknown, command: string, path: string): TreeVersionArt {
  const obj = expectRecord(value, command, path);
  return {
    connection_art: parseStringMap(obj, "connection_art", command),
    extra_images: parseExtraImages(obj, command, path),
    images: parseStringMap(obj, "images", command),
    sprites: parseTreeSprites(obj["sprites"], command, `${path}.sprites`),
  };
}

function parseTrees(obj: JsonObject, command: string): Readonly<Record<string, TreeVersionArt>> {
  const record = expectRecord(obj["trees"], command, "trees");
  const result: Record<string, TreeVersionArt> = {};
  for (const [version, art] of Object.entries(record)) {
    result[version] = parseTreeVersionArt(art, command, `trees.${version}`);
  }
  return result;
}

/** Validates an optional `GameAssetManifest` returned by `get_game_asset_manifest`. */
function parseGameAssetManifest(value: unknown, command: string): GameAssetManifest | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  const exportHash = expectNullableString(obj, "export_hash", command) ?? undefined;
  return {
    ascendancy_portraits: parseStringMap(obj, "ascendancy_portraits", command),
    ...(exportHash !== undefined && { export_hash: exportHash }),
    game: parseGameValue(obj["game"], command, "game"),
    gem_backgrounds: parseOptionalSpriteRectMap(obj, "gem_backgrounds", command),
    gem_icons: parseOptionalSpriteRectMap(obj, "gem_icons", command),
    skill_icons: parseOptionalStringMap(obj, "skill_icons", command),
    trees: parseTrees(obj, command),
    ui_icons: parseStringMap(obj, "ui_icons", command),
    upstream_commit: expectString(obj, "upstream_commit", command),
  };
}

export { parseGameAssetManifest };
