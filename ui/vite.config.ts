import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  build: {
    // Keep bundled fonts as external files so the `default-src 'self'` CSP never blocks data: URLs.
    assetsInlineLimit: 0,
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            {
              name: "react-vendor",
              priority: 20,
              test: /node_modules[\\/](?:react|react-dom|scheduler)[\\/]/u,
            },
            {
              name: "mock-backend",
              priority: 10,
              test: /src[\\/]backend[\\/]mock-/u,
            },
          ],
        },
      },
    },
  },
  plugins: [react()],
  test: {
    // A `.test.ts` file that needs a DOM starts with `// @vitest-environment jsdom`.
    pool: "threads",
    projects: [
      { test: { environment: "node", include: ["src/**/*.test.ts"], name: "node" } },
      { test: { environment: "jsdom", include: ["src/**/*.test.tsx"], name: "jsdom" } },
    ],
    setupFiles: ["./src/testing/setup.ts"],
  },
});
