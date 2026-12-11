import { afterEach, describe, expect, it } from "vitest";
import { movePresets } from "./move-presets";

const PRESETS = '[{"config_set":1,"item_set":1,"name":"Boss","skill_set":1,"tree_spec":1}]';
const OTHER = '[{"config_set":2,"item_set":1,"name":"Map","skill_set":1,"tree_spec":1}]';

function stored(): Record<string, string | null> {
  return Object.fromEntries(
    Array.from({ length: localStorage.length }, (_unused, index) => {
      const key = localStorage.key(index) ?? "";
      return [key, localStorage.getItem(key)];
    }),
  );
}

afterEach(() => {
  localStorage.clear();
});

describe("presets follow a rename", () => {
  it("moves the presets of a build", () => {
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.A", PRESETS);
    localStorage.setItem("pobrs.loadoutPresets.poe2.saved.A", OTHER);
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.B", OTHER);
    movePresets("build", "A", "Dir/C");
    expect(stored()).toStrictEqual({
      "pobrs.loadoutPresets.poe1.saved.B": OTHER,
      "pobrs.loadoutPresets.poe1.saved.Dir/C": PRESETS,
      "pobrs.loadoutPresets.poe2.saved.Dir/C": OTHER,
    });
  });

  it("moves the presets of every build in a folder, and no other folder", () => {
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.Old/A", PRESETS);
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.Old/Sub/B", OTHER);
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.Older/A", OTHER);
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.Old", OTHER);
    movePresets("folder", "Old", "New");
    expect(stored()).toStrictEqual({
      "pobrs.loadoutPresets.poe1.saved.New": OTHER,
      "pobrs.loadoutPresets.poe1.saved.New/A": PRESETS,
      "pobrs.loadoutPresets.poe1.saved.New/Sub/B": OTHER,
      "pobrs.loadoutPresets.poe1.saved.Older/A": OTHER,
    });
  });

  it("does not move the presets of a build for the rename of a folder of that name", () => {
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.Boss", PRESETS);
    movePresets("folder", "Bos", "X");
    expect(stored()).toStrictEqual({ "pobrs.loadoutPresets.poe1.saved.Boss": PRESETS });
  });

  it("moves the old-style keys to the new style, and the new style wins when both exist", () => {
    localStorage.setItem("pobrs.loadoutPresets.poe1.Dir/A", OTHER);
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.Dir/A", PRESETS);
    localStorage.setItem("pobrs.loadoutPresets.poe1.Dir/B", OTHER);
    localStorage.setItem("pobrs.loadoutPresets.poe1.unsaved", PRESETS);
    movePresets("folder", "Dir", "Sub");
    expect(stored()).toStrictEqual({
      "pobrs.loadoutPresets.poe1.saved.Sub/A": PRESETS,
      "pobrs.loadoutPresets.poe1.saved.Sub/B": OTHER,
      "pobrs.loadoutPresets.poe1.unsaved": PRESETS,
    });
  });

  it("replaces the presets that a removed build left at the new path", () => {
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.A", PRESETS);
    localStorage.setItem("pobrs.loadoutPresets.poe1.saved.B", OTHER);
    movePresets("build", "A", "B");
    expect(stored()).toStrictEqual({ "pobrs.loadoutPresets.poe1.saved.B": PRESETS });
  });
});
