// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { createHistory, saveBuild } from "./mock-saved";
import { describe, expect, it } from "vitest";
import { blankBuild } from "./mock-demo";

function save(name: string): readonly string[] {
  return saveBuild(createHistory(), blankBuild("poe1", false), name);
}

describe("mock saved build names", () => {
  it("rejects Windows reserved device names, also before a dot", () => {
    for (const name of [
      "CON",
      "nul",
      "Aux",
      "PRN",
      "COM1",
      "com9",
      "LPT5",
      "CON.foo",
      "nul.tar.gz",
    ]) {
      expect(() => save(name)).toThrow("reserved device name");
    }
    for (const name of ["CONSOLE", "COM0", "COM10", "LPT", "my CON", "xCON.foo"]) {
      expect(save(name)).toStrictEqual([name]);
    }
  });

  it("limits the file name to 255 UTF-8 bytes", () => {
    expect(save("漢".repeat(80))).toHaveLength(1);
    expect(save("a".repeat(251))).toHaveLength(1);
    for (const name of ["漢".repeat(84), "😀".repeat(64), "a".repeat(252)]) {
      expect(() => save(name)).toThrow("too long");
    }
    expect(save("😀".repeat(62))).toHaveLength(1);
  });

  it("rejects C1 control characters", () => {
    expect(() => save("a\u0085b")).toThrow("forbidden character");
    expect(() => save("a\u009Fb")).toThrow("forbidden character");
    expect(() => save("a\u0080b")).toThrow("forbidden character");
  });
});
