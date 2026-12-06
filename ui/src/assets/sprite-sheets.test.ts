// Load counts and frame times read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// A cache test follows one sheet through its load steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createSpriteSheetCache } from "./sprite-sheets";

type Handler = () => void;

class FakeImage {
  static created: FakeImage[] = [];
  decoding = "";
  src = "";
  readonly handlers = new Map<string, Handler[]>();

  constructor() {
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
});
