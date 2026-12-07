// SpriteRect matches the Rust JSON contract field names `w` and `h`.
/* oxlint-disable eslint/id-length */

/** A sprite rectangle inside a sprite sheet image. */
interface SpriteRect {
  /** Relative path to the sheet under `assets/{game}/` (for example `"tree/skills-3.jpg"`). */
  readonly sheet: string;
  /** Left pixel coordinate inside the sheet. */
  readonly x: number;
  /** Top pixel coordinate inside the sheet. */
  readonly y: number;
  /** Width in pixels inside the sheet. */
  readonly w: number;
  /** Height in pixels inside the sheet. */
  readonly h: number;
  /** Pre-downscale width in pixels when the sheet was downscaled during export. */
  readonly orig_w?: number | undefined;
  /** Pre-downscale height in pixels when the sheet was downscaled during export. */
  readonly orig_h?: number | undefined;
}

/** A class illustration positioned on the passive tree canvas (`PoE` 1). */
interface ExtraTreeImage {
  readonly x: number;
  readonly y: number;
  readonly image: string;
}

/** Complete visual asset manifest for one game (`assets/{game}/manifest.json`). */
interface GameAssetManifest {
  readonly game: "poe1" | "poe2";
  readonly tree_version: string;
  readonly upstream_commit: string;
  /** Content hash of the exported asset bundle for cache-busting, when present. */
  readonly export_hash?: string | undefined;
  readonly tree_sprites: Readonly<Record<string, Readonly<Record<string, SpriteRect>>>>;
  readonly extra_images: readonly ExtraTreeImage[];
  readonly ui_icons: Readonly<Record<string, string>>;
  readonly ascendancy_portraits: Readonly<Record<string, string>>;
  readonly gem_icons: Readonly<Record<string, SpriteRect>>;
  readonly gem_backgrounds: Readonly<Record<string, SpriteRect>>;
  /** Maps `PoE` 2 `grantedEffectId` to its exact key in `gem_icons`. */
  readonly skill_icons?: Readonly<Record<string, string>> | undefined;
}

export type { ExtraTreeImage, GameAssetManifest, SpriteRect };
