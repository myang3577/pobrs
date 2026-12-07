import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  build: {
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
  server: {
    port: 1420,
    strictPort: true,
  },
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
