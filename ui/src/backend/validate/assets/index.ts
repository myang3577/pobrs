// SpriteRect matches the Rust JSON contract field names `w` and `h`.
// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable eslint/id-length */

import type { ExtraTreeImage, GameAssetManifest, SpriteRect } from "../../types";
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

function parseTreeSprites(
  obj: JsonObject,
  command: string,
): Readonly<Record<string, Readonly<Record<string, SpriteRect>>>> {
  const record = expectRecord(obj["tree_sprites"], command, "'tree_sprites'");
  const result: Record<string, Readonly<Record<string, SpriteRect>>> = {};
  for (const [category, entries] of Object.entries(record)) {
    result[category] = parseSpriteRectMap(entries, command, `tree_sprites.${category}`);
  }
  return result;
}

function parseExtraImages(obj: JsonObject, command: string): readonly ExtraTreeImage[] {
  if (obj["extra_images"] === undefined) {
    return [];
  }
  return expectArray(obj, "extra_images", command).map((entry, idx) => {
    const item = expectRecord(entry, command, `extra_images[${idx}]`);
    return {
      image: expectString(item, "image", command),
      x: expectNumber(item, "x", command),
      y: expectNumber(item, "y", command),
    };
  });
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
    extra_images: parseExtraImages(obj, command),
    game: parseGameValue(obj["game"], command, "game"),
    gem_backgrounds: parseOptionalSpriteRectMap(obj, "gem_backgrounds", command),
    gem_icons: parseOptionalSpriteRectMap(obj, "gem_icons", command),
    skill_icons: parseOptionalStringMap(obj, "skill_icons", command),
    tree_sprites: parseTreeSprites(obj, command),
    tree_version: expectString(obj, "tree_version", command),
    ui_icons: parseStringMap(obj, "ui_icons", command),
    upstream_commit: expectString(obj, "upstream_commit", command),
  };
}

export { parseGameAssetManifest };
