// Setup of every test file. Vitest runs it before each test file.

// The canvas context uses null.
/* oxlint-disable unicorn/no-null */

import { afterEach, beforeEach, vi } from "vitest";
import { cleanup } from "@testing-library/react";

beforeEach(() => {
  // Jsdom has no canvas. The tree view skips drawing without a context.
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});
