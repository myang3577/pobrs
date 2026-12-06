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
              test: /node_modules[\\/](?:react|react-dom|scheduler)[\\/]/u,
            },
            {
              name: "mock-backend",
              test: /src[\\/]backend[\\/]mock-build[\\/]/u,
            },
            {
              name: "tree",
              test: /src[\\/]tree[\\/]/u,
            },
            {
              name: "items",
              test: /src[\\/]tabs[\\/]items[\\/]/u,
            },
          ],
          includeDependenciesRecursively: false,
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
