import type { Game, GameAssetManifest } from "../backend/types";

const ASSET_PROTOCOL = "pobrs-asset";
const MAC_LINUX_ORIGIN = "pobrs-asset://localhost";
const WINDOWS_ORIGIN = "http://pobrs-asset.localhost";
const INITIAL_REVISION = 0;

function convertTauriAssetUrl(filePath: string): string | undefined {
  const internals: unknown = Reflect.get(globalThis, "__TAURI_INTERNALS__");
  if (typeof internals !== "object" || internals === null) {
    return undefined;
  }
  const fn: unknown = Reflect.get(internals, "convertFileSrc");
  if (typeof fn !== "function") {
    return undefined;
  }
  const converted: unknown = Reflect.apply(fn, internals, [filePath, ASSET_PROTOCOL]);
  if (typeof converted === "string") {
    return converted;
  }
  return undefined;
}

function isWindowsHost(): boolean {
  if (typeof navigator === "undefined") {
    return false;
  }
  return navigator.userAgent.includes("Windows");
}

function fallbackAssetUrl(game: Game, relativePath: string): string {
  const encodedPath = relativePath
    .split("/")
    .map((segment) => encodeURIComponent(segment))
    .join("/");
  if (isWindowsHost()) {
    return `${WINDOWS_ORIGIN}/${game}/${encodedPath}`;
  }
  return `${MAC_LINUX_ORIGIN}/${game}/${encodedPath}`;
}

function baseAssetUrl(game: Game, relativePath: string): string {
  const converted = convertTauriAssetUrl(`${game}/${relativePath}`);
  if (converted !== undefined) {
    // Tauri's convertFileSrc percent-encodes path separators as %2F; restore `/` so the
    // `pobrs-asset` protocol handler splits `{game}/{relativePath}` cleanly.
    return converted.replaceAll(/%2f/giu, "/");
  }
  return fallbackAssetUrl(game, relativePath);
}

function appendVersion(url: string, version: string | undefined): string {
  if (version === undefined || version === "") {
    return url;
  }
  if (url.includes("?")) {
    return `${url}&v=${encodeURIComponent(version)}`;
  }
  return `${url}?v=${encodeURIComponent(version)}`;
}

/**
 * Builds the `pobrs-asset://` custom protocol URL for an exported game visual asset.
 *
 * Uses Tauri's runtime `convertFileSrc` when available, falling back to
 * `http://pobrs-asset.localhost/{game}/{path}` on Windows WebView2 and
 * `pobrs-asset://localhost/{game}/{path}` on macOS and Linux. Appends `?v=` when `version` is set.
 */
function assetUrl(game: Game, relativePath: string, version?: string): string {
  return appendVersion(baseAssetUrl(game, relativePath), version);
}

function manifestVersionToken(manifest: GameAssetManifest | undefined): string {
  if (manifest?.export_hash !== undefined && manifest.export_hash !== "") {
    return manifest.export_hash;
  }
  return manifest?.upstream_commit ?? "";
}

/**
 * Computes a cache-busting version token from the manifest export hash (falling back to
 * `upstream_commit` when `export_hash` is absent or empty) and optional reload revision.
 *
 * Returns the non-empty `export_hash` or `upstream_commit` on initial load, `{token}-{revision}`
 * (or `{revision}` when neither is present) after an in-session data reload, or `undefined` when
 * neither is present on initial load.
 */
function assetVersion(
  manifest: GameAssetManifest | undefined,
  revision = INITIAL_REVISION,
): string | undefined {
  const token = manifestVersionToken(manifest);
  if (revision > INITIAL_REVISION) {
    if (token !== "") {
      return `${token}-${revision}`;
    }
    return String(revision);
  }
  if (token !== "") {
    return token;
  }
  return undefined;
}

export { assetUrl, assetVersion };
