// Playwright config literals (port, retries) and Node process lookup read clearer inline.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import { defineConfig, devices } from "@playwright/test";

interface ProcessEnvGlobal {
  readonly process?: { readonly env?: Readonly<Record<string, string | undefined>> };
}

const isCi = Boolean((globalThis as ProcessEnvGlobal).process?.env?.["CI"]);

export default defineConfig({
  forbidOnly: isCi,
  fullyParallel: true,
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
  retries: isCi ? 1 : 0,
  testDir: "e2e",
  testMatch: "**/*.e2e.ts",
  use: { baseURL: "http://localhost:4173", trace: "retain-on-failure" },
  webServer: {
    command: "pnpm exec vite preview --port 4173 --strictPort",
    reuseExistingServer: !isCi,
    url: "http://localhost:4173",
  },
});
