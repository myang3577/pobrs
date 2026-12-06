// Test hooks use small fixtures and deferred promises.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, vitest/max-expects */

import type { Game, GameAssetManifest, IpcClient } from "../backend/types";
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { assetUrl } from "./asset-url";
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
    extra_images: [],
    game,
    gem_backgrounds: {},
    gem_icons: {},
    tree_sprites: {},
    tree_version: TREE_VERSIONS[game],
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
});

describe(assetUrl, () => {
  it("uses pobrs-asset://localhost on macOS and Linux and encodes each segment", () => {
    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      value: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15",
    });
    expect(assetUrl("poe1", "tree/skills 0/my#icon.png")).toBe(
      "pobrs-asset://localhost/poe1/tree/skills%200/my%23icon.png",
    );
    expect(
      assetUrl("poe2", "ui/spirit orb.webp", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36"),
    ).toBe("pobrs-asset://localhost/poe2/ui/spirit%20orb.webp");
  });

  it("uses http://pobrs-asset.localhost on Windows WebView2", () => {
    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Edg/120.0.0.0",
    });
    expect(assetUrl("poe2", "portraits/Stormweaver Icon.webp")).toBe(
      "http://pobrs-asset.localhost/poe2/portraits/Stormweaver%20Icon.webp",
    );
  });
});

interface HookProps {
  readonly game: Game;
  readonly loaded: boolean;
}

describe(useGameAssetManifest, () => {
  it("fetches when loaded, caches across game switches, and returns undefined when unloaded", async () => {
    const poe1Manifest = manifestFor("poe1", "commit-1");
    const poe2Manifest = manifestFor("poe2", "commit-poe2");
    const getGameAssetManifest = vi.fn<(game: Game) => Promise<GameAssetManifest | undefined>>();
    const client: IpcClient = { ...createMockClient(), getGameAssetManifest };

    getGameAssetManifest.mockResolvedValueOnce(poe1Manifest);
    const { result, rerender } = renderHook(
      ({ game, loaded }: HookProps) => useGameAssetManifest(client, game, loaded),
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
      ({ game }: Readonly<{ game: Game }>) => useGameAssetManifest(client, game, true),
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
