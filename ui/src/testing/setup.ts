// Setup of every test file. Vitest runs it before each test file.

// The canvas context uses null.
/* oxlint-disable unicorn/no-null */

import { afterEach, beforeEach, vi } from "vitest";

// The node environment has no DOM. Do not load the DOM libraries there.
async function loadDomCleanup(): Promise<(() => void) | undefined> {
  if (typeof document !== "undefined") {
    const { cleanup } = await import("@testing-library/react");
    return cleanup;
  }
  return undefined;
}

const cleanupDom = await loadDomCleanup();

beforeEach(() => {
  if (cleanupDom !== undefined) {
    // Jsdom has no canvas. The tree view skips drawing without a context.
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  }
});

afterEach(() => {
  cleanupDom?.();
  vi.restoreAllMocks();
});
