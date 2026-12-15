// @vitest-environment jsdom

// Test hooks use small fixtures and deferred promises.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, vitest/max-expects */

import type { Game, GameAssetManifest, IpcClient } from "../backend/types";
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { assetUrl, assetVersion } from "./asset-url";
import { createDeferred } from "../testing/test-support";
import { createMockClient } from "../backend/mock-backend";
import { useGameAssetManifest } from "./use-asset-manifest";

const TREE_VERSIONS: Readonly<Record<Game, string>> = {
  poe1: "3_30",
  poe2: "0_5",
};

function manifestFor(game: Game, commit: string): GameAssetManifest {
  return {
    ascendancy_portraits: {},
    game,
    gem_backgrounds: {},
    gem_icons: {},
    trees: {
      [TREE_VERSIONS[game]]: { connection_art: {}, extra_images: [], images: {}, sprites: {} },
    },
    ui_icons: { orb: "ui/orb.png" },
    upstream_commit: commit,
  };
}

const originalUserAgent = navigator.userAgent;

afterEach(() => {
  Object.defineProperty(navigator, "userAgent", {
    configurable: true,
    value: originalUserAgent,
  });
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe(assetUrl, () => {
  it("uses pobrs-asset://localhost on macOS and Linux, encodes segments, and appends version", () => {
    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      value: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15",
    });
    expect(assetUrl("poe1", "tree/skills 0/my#icon.png")).toBe(
      "pobrs-asset://localhost/poe1/tree/skills%200/my%23icon.png",
    );
    expect(assetUrl("poe2", "ui/spirit orb.webp", "deadbeef")).toBe(
      "pobrs-asset://localhost/poe2/ui/spirit%20orb.webp?v=deadbeef",
    );
  });

  it("uses http://pobrs-asset.localhost on Windows WebView2", () => {
    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Edg/120.0.0.0",
    });
    expect(assetUrl("poe2", "portraits/Stormweaver Icon.webp", "rev 2")).toBe(
      "http://pobrs-asset.localhost/poe2/portraits/Stormweaver%20Icon.webp?v=rev%202",
    );
  });

  it("delegates to Tauri convertFileSrc when __TAURI_INTERNALS__ is present", () => {
    const convertFileSrc = vi.fn<(path: string, protocol: string) => string>(
      (path, protocol) => `https://${protocol}.localhost/${encodeURIComponent(path)}`,
    );
    Object.assign(globalThis, { __TAURI_INTERNALS__: { convertFileSrc } });
    expect(assetUrl("poe1", "tree/skills 0/sheet.jpg", "abc123")).toBe(
      "https://pobrs-asset.localhost/poe1/tree/skills%200/sheet.jpg?v=abc123",
    );
    expect(convertFileSrc).toHaveBeenCalledWith("poe1/tree/skills 0/sheet.jpg", "pobrs-asset");
  });

  it("derives cache-busting versions from export_hash, upstream_commit, and reload revision", () => {
    const manifest = manifestFor("poe1", "abc123");
    const withExportHash: GameAssetManifest = { ...manifest, export_hash: "hash999" };
    const withEmptyExportHash: GameAssetManifest = { ...manifest, export_hash: "" };
    const absent: GameAssetManifest | undefined = undefined;
    expect(assetVersion(manifest)).toBe("abc123");
    expect(assetVersion(manifest, 2)).toBe("abc123-2");
    expect(assetVersion(withExportHash)).toBe("hash999");
    expect(assetVersion(withExportHash, 3)).toBe("hash999-3");
    expect(assetVersion(withEmptyExportHash)).toBe("abc123");
    expect(assetVersion(manifestFor("poe1", ""), 1)).toBe("1");
    expect(assetVersion(absent)).toBeUndefined();
  });
});

interface HookProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly revision?: string;
}

describe(useGameAssetManifest, () => {
  it("fetches when loaded, caches across game switches, and returns undefined when unloaded", async () => {
    const poe1Manifest = manifestFor("poe1", "commit-1");
    const poe2Manifest = manifestFor("poe2", "commit-poe2");
    const getGameAssetManifest = vi.fn<(game: Game) => Promise<GameAssetManifest | undefined>>();
    const client: IpcClient = { ...createMockClient(), getGameAssetManifest };

    getGameAssetManifest.mockResolvedValueOnce(poe1Manifest);
    const { result, rerender } = renderHook(
      ({ game, loaded, revision }: HookProps) =>
        useGameAssetManifest(client, { game, loaded, revision }),
      { initialProps: { game: "poe1" as Game, loaded: false } },
    );

    expect(result.current).toBeUndefined();
    expect(getGameAssetManifest).not.toHaveBeenCalled();

    rerender({ game: "poe1", loaded: true });
    await waitFor(() => {
      expect(result.current).toStrictEqual(poe1Manifest);
    });
    expect(getGameAssetManifest.mock.calls).toStrictEqual([["poe1"]]);

    // Switch to poe2 then back to poe1: poe1 returns from cache without re-fetching.
    getGameAssetManifest.mockResolvedValueOnce(poe2Manifest);
    rerender({ game: "poe2", loaded: true });
    await waitFor(() => {
      expect(result.current).toStrictEqual(poe2Manifest);
    });
    rerender({ game: "poe1", loaded: true });
    expect(result.current).toStrictEqual(poe1Manifest);
    expect(getGameAssetManifest).toHaveBeenCalledTimes(2);

    rerender({ game: "poe1", loaded: false });
    expect(result.current).toBeUndefined();
  });

  it("refetches when data reloads with a new revision and does not cache IPC errors", async () => {
    const first = manifestFor("poe1", "commit-1");
    const second = manifestFor("poe1", "commit-2");
    const getGameAssetManifest = vi
      .fn<(game: Game) => Promise<GameAssetManifest | undefined>>()
      .mockResolvedValueOnce(first)
      .mockRejectedValueOnce(new Error("transient IPC failure"))
      .mockResolvedValueOnce(second);
    const client: IpcClient = { ...createMockClient(), getGameAssetManifest };

    const { result, rerender } = renderHook(
      ({ game, loaded, revision }: HookProps) =>
        useGameAssetManifest(client, { game, loaded, revision }),
      { initialProps: { game: "poe1" as Game, loaded: true, revision: "0:/dirA" } },
    );

    await waitFor(() => {
      expect(result.current).toStrictEqual(first);
    });

    // Reload triggers a fetch that rejects: stale manifest is cleared and failure is not cached.
    rerender({ game: "poe1", loaded: true, revision: "1:/dirB" });
    await waitFor(() => {
      expect(getGameAssetManifest).toHaveBeenCalledTimes(2);
    });
    expect(result.current).toBeUndefined();

    // Switching away and back (or next reload) retries the IPC fetch and returns the new manifest.
    rerender({ game: "poe1", loaded: false, revision: "1:/dirB" });
    rerender({ game: "poe1", loaded: true, revision: "1:/dirB" });
    await waitFor(() => {
      expect(result.current).toStrictEqual(second);
    });
    expect(getGameAssetManifest).toHaveBeenCalledTimes(3);
  });

  it("ignores stale responses when game switches before an in-flight request resolves", async () => {
    const slowPoe1 = createDeferred<GameAssetManifest | undefined>();
    const fastPoe2 = createDeferred<GameAssetManifest | undefined>();
    const poe1Manifest = manifestFor("poe1", "slow-1");
    const poe2Manifest = manifestFor("poe2", "fast-2");
    const getGameAssetManifest = vi
      .fn<(game: Game) => Promise<GameAssetManifest | undefined>>()
      .mockImplementationOnce(async () => slowPoe1.promise)
      .mockImplementationOnce(async () => fastPoe2.promise);
    const client: IpcClient = { ...createMockClient(), getGameAssetManifest };

    const { result, rerender } = renderHook(
      ({ game }: Readonly<{ game: Game }>) => useGameAssetManifest(client, { game, loaded: true }),
      { initialProps: { game: "poe1" as Game } },
    );

    rerender({ game: "poe2" });
    await act(async () => {
      fastPoe2.resolve(poe2Manifest);
      await fastPoe2.promise;
    });
    expect(result.current).toStrictEqual(poe2Manifest);

    // Resolve the stale poe1 request after poe2 is active; active manifest must remain poe2.
    await act(async () => {
      slowPoe1.resolve(poe1Manifest);
      await slowPoe1.promise;
    });
    expect(result.current).toStrictEqual(poe2Manifest);
  });
});
