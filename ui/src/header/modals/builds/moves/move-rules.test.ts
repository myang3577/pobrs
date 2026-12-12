// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { canMoveTo, destinationPath } from "./move-rules";
import { describe, expect, it } from "vitest";
import type { SavedBuildList } from "../../../../backend/types";

function listOf(paths: readonly string[]): SavedBuildList {
  return {
    builds: paths.map((path) => ({
      ascend_class_name: null,
      class_name: null,
      game: "poe1",
      level: null,
      modified: null,
      path,
    })),
    folders: [],
  };
}

describe("moves of the saved build list", () => {
  it("moves an entry only to another folder, and a folder not into itself", () => {
    expect(canMoveTo({ kind: "build", path: "Acts/A" }, "")).toBe(true);
    expect(canMoveTo({ kind: "build", path: "Acts/A" }, "Acts")).toBe(false);
    expect(canMoveTo({ kind: "folder", path: "Acts" }, "Acts/Boss")).toBe(false);
    expect(canMoveTo({ kind: "folder", path: "Acts" }, "Actsx")).toBe(true);
  });

  it("names a build like upstream GetDestName when its name is taken", () => {
    const list = listOf(["A", "Acts/A", "Acts/A[2]"]);
    expect(destinationPath(list, { kind: "build", path: "B/A" }, "")).toBe("A[2]");
    expect(destinationPath(list, { kind: "build", path: "A" }, "Acts")).toBe("Acts/A[3]");
    expect(destinationPath(list, { kind: "build", path: "A" }, "Boss")).toBe("Boss/A");
    expect(destinationPath(list, { kind: "folder", path: "Acts" }, "Boss")).toBe("Boss/Acts");
  });
});
