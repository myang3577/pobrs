import type { Game } from "../backend/types";

const MAC_LINUX_ORIGIN = "pobrs-asset://localhost";
const WINDOWS_ORIGIN = "http://pobrs-asset.localhost";

function isWindowsHost(userAgent?: string): boolean {
  if (userAgent !== undefined) {
    return userAgent.includes("Windows");
  }
  if (typeof navigator === "undefined") {
    return false;
  }
  return navigator.userAgent.includes("Windows");
}

/**
 * Builds the `pobrs-asset://` custom protocol URL for an exported game visual asset.
 *
 * Uses `http://pobrs-asset.localhost/{game}/{path}` on Windows WebView2 and
 * `pobrs-asset://localhost/{game}/{path}` on macOS and Linux, percent-encoding each path segment
 * while preserving `/` separators.
 */
function assetUrl(game: Game, relativePath: string, userAgent?: string): string {
  const encodedPath = relativePath
    .split("/")
    .map((segment) => encodeURIComponent(segment))
    .join("/");
  if (isWindowsHost(userAgent)) {
    return `${WINDOWS_ORIGIN}/${game}/${encodedPath}`;
  }
  return `${MAC_LINUX_ORIGIN}/${game}/${encodedPath}`;
}

export { assetUrl };
