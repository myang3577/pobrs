// Load counts and frame times read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// A cache test follows one sheet through its load steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createDeferred } from "../testing/test-support";
import { createSpriteSheetCache } from "./sprite-sheets";

type Handler = () => void;

class FakeImage {
  static created: FakeImage[] = [];
  static nextDecode: (() => Promise<void>) | undefined = undefined;
  decoding = "";
  src = "";
  decode?: () => Promise<void>;
  readonly handlers = new Map<string, Handler[]>();

  constructor() {
    if (FakeImage.nextDecode !== undefined) {
      this.decode = FakeImage.nextDecode;
    }
    FakeImage.created.push(this);
  }

  addEventListener(type: string, handler: Handler): void {
    this.handlers.set(type, [...(this.handlers.get(type) ?? []), handler]);
  }

  fire(type: "error" | "load"): void {
    for (const handler of this.handlers.get(type) ?? []) {
      handler();
    }
  }
}

const frames: FrameRequestCallback[] = [];

function runFrames(): void {
  for (const frame of frames.splice(0)) {
    frame(0);
  }
}

beforeEach(() => {
  FakeImage.created = [];
  FakeImage.nextDecode = undefined;
  frames.length = 0;
  vi.stubGlobal("Image", FakeImage);
  vi.stubGlobal("requestAnimationFrame", (frame: FrameRequestCallback) => frames.push(frame));
  vi.stubGlobal("navigator", { userAgent: "Macintosh" });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

function onlyImage(): FakeImage {
  const [image] = FakeImage.created;
  if (image === undefined) {
    throw new Error("no image was created");
  }
  return image;
}

function startDeferredDecodeSheet(path: string): {
  readonly cache: ReturnType<typeof createSpriteSheetCache>;
  readonly calls: () => number;
  readonly deferred: ReturnType<typeof createDeferred<boolean>>;
} {
  const deferred = createDeferred<boolean>();
  FakeImage.nextDecode = async (): Promise<void> => {
    await deferred.promise;
  };
  const cache = createSpriteSheetCache();
  let count = 0;
  cache.subscribe(() => {
    count += 1;
  });
  cache.get("poe1", path);
  onlyImage().fire("load");
  return { cache, calls: () => count, deferred };
}

describe("sprite sheet cache", () => {
  it("starts one load per sheet and returns the image once it is ready", () => {
    const cache = createSpriteSheetCache();
    expect(cache.get("poe1", "tree/skills-3.jpg")).toBeUndefined();
    expect(cache.get("poe1", "tree/skills-3.jpg")).toBeUndefined();
    expect(FakeImage.created).toHaveLength(1);
    const image = onlyImage();
    expect(image.src).toBe("pobrs-asset://localhost/poe1/tree/skills-3.jpg");
    expect(cache.status("poe1", "tree/skills-3.jpg")).toBe("loading");
    image.fire("load");
    expect(cache.status("poe1", "tree/skills-3.jpg")).toBe("ready");
    expect(cache.get("poe1", "tree/skills-3.jpg")).toBe(image);
  });

  it("tells the subscribers once per frame after sheets load", () => {
    const cache = createSpriteSheetCache();
    let calls = 0;
    const unsubscribe = cache.subscribe(() => {
      calls += 1;
    });
    cache.get("poe1", "a.png");
    cache.getUiImage("poe1", "ui/ring.png");
    for (const image of FakeImage.created) {
      image.fire("load");
    }
    expect(calls).toBe(0);
    runFrames();
    expect(calls).toBe(1);
    expect(cache.version()).toBe(1);
    unsubscribe();
    cache.get("poe1", "b.png");
    FakeImage.created.at(-1)?.fire("load");
    runFrames();
    expect(calls).toBe(1);
  });

  it("never retries a failed sheet for the same version, but refetches when version changes", () => {
    const cache = createSpriteSheetCache();
    let notifications = 0;
    cache.subscribe(() => {
      notifications += 1;
    });
    cache.get("poe2", "tree/missing.png", "v1");
    const first = onlyImage();
    expect(first.src).toBe("pobrs-asset://localhost/poe2/tree/missing.png?v=v1");
    first.fire("error");
    expect(cache.status("poe2", "tree/missing.png", "v1")).toBe("failed");
    expect(cache.get("poe2", "tree/missing.png", "v1")).toBeUndefined();
    expect(FakeImage.created).toHaveLength(1);

    // A reloaded manifest bumps the version, evicting old entries and retrying failed sheets.
    expect(cache.get("poe2", "tree/missing.png", "v2")).toBeUndefined();
    expect(FakeImage.created).toHaveLength(2);
    const [, second] = FakeImage.created;
    expect(second?.src).toBe("pobrs-asset://localhost/poe2/tree/missing.png?v=v2");
    expect(cache.status("poe2", "tree/missing.png", "v1")).toBeUndefined();
    // Stale load completion on evicted v1 image does not notify.
    first.fire("load");
    runFrames();
    expect(notifications).toBe(0);

    second?.fire("load");
    runFrames();
    expect(notifications).toBe(1);
    expect(cache.get("poe2", "tree/missing.png", "v2")).toBe(second);
  });

  it("keeps the sheets of each game apart", () => {
    const cache = createSpriteSheetCache();
    cache.get("poe1", "tree/frame.png");
    onlyImage().fire("load");
    expect(cache.get("poe2", "tree/frame.png")).toBeUndefined();
    expect(FakeImage.created).toHaveLength(2);
    expect(FakeImage.created[1]?.src).toBe("pobrs-asset://localhost/poe2/tree/frame.png");
  });

  it("forgets sheets on clear, and loads in flight no longer notify", () => {
    const cache = createSpriteSheetCache();
    const listener = vi.fn<() => void>();
    cache.subscribe(listener);
    cache.get("poe1", "a.png");
    cache.clear();
    onlyImage().fire("load");
    runFrames();
    expect(listener).not.toHaveBeenCalled();
    expect(cache.status("poe1", "a.png")).toBeUndefined();
  });

  it("loads nothing where the environment has no Image", () => {
    Reflect.deleteProperty(globalThis, "Image");
    const cache = createSpriteSheetCache();
    expect(cache.get("poe1", "a.png")).toBeUndefined();
    expect(cache.status("poe1", "a.png")).toBeUndefined();
  });

  it("waits for async image.decode() before marking the sheet ready", async () => {
    const { cache, calls, deferred } = startDeferredDecodeSheet("tree/skills.png");

    expect(cache.status("poe1", "tree/skills.png")).toBe("loading");
    expect(cache.get("poe1", "tree/skills.png")).toBeUndefined();

    deferred.resolve(true);
    await vi.waitFor(() => {
      expect(cache.status("poe1", "tree/skills.png")).toBe("ready");
    });
    expect(cache.get("poe1", "tree/skills.png")).toBe(onlyImage());
    runFrames();
    expect(calls()).toBe(1);
  });

  it("still marks a loaded sheet ready if image.decode() rejects", async () => {
    FakeImage.nextDecode = async (): Promise<void> => {
      await Promise.resolve();
      throw new Error("decode resource limit");
    };

    const cache = createSpriteSheetCache();
    let calls = 0;
    cache.subscribe(() => {
      calls += 1;
    });
    cache.get("poe2", "tree/large.png");

    onlyImage().fire("load");
    await vi.waitFor(() => {
      expect(cache.status("poe2", "tree/large.png")).toBe("ready");
    });
    expect(cache.get("poe2", "tree/large.png")).toBe(onlyImage());
    runFrames();
    expect(calls).toBe(1);
  });

  it("ignores late decode() resolution after clear()", async () => {
    const { cache, calls, deferred } = startDeferredDecodeSheet("tree/skills.png");
    cache.clear();

    deferred.resolve(true);
    await deferred.promise;
    await Promise.resolve();
    runFrames();
    expect(calls()).toBe(0);
    expect(cache.status("poe1", "tree/skills.png")).toBeUndefined();
  });

  it("ignores late decode() resolution after version eviction", async () => {
    const deferred = createDeferred<boolean>();
    FakeImage.nextDecode = async (): Promise<void> => {
      await deferred.promise;
    };
    const cache = createSpriteSheetCache();
    let calls = 0;
    cache.subscribe(() => {
      calls += 1;
    });
    cache.get("poe1", "tree/skills.png", "v1");
    const first = onlyImage();
    first.fire("load");

    // Version bump evicts v1 while its decode is still in flight.
    FakeImage.nextDecode = undefined;
    cache.get("poe1", "tree/skills.png", "v2");
    deferred.resolve(true);
    await deferred.promise;
    await Promise.resolve();
    runFrames();
    expect(calls).toBe(0);
    expect(cache.status("poe1", "tree/skills.png", "v2")).toBe("loading");
  });
});
