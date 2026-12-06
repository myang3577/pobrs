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
    environment: "jsdom",
    setupFiles: ["./src/testing/setup.ts"],
  },
});
