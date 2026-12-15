import { describe, expect, it } from "vitest";
import { conquerorType } from "./conqueror";

/** The item text of a timeless jewel, as the tree reads it: the title, then the item. */
function jewel(title: string, line: string): string {
  return `${title}\nRarity: UNIQUE\n${title}\nTimeless Jewel\n--------\n${line}\nPassives in radius are Conquered by the X`;
}

describe(conquerorType, () => {
  it("reads the PoE 1 conqueror type from each timeless jewel line", () => {
    const cases: readonly (readonly [string, string])[] = [
      ["Bathed in the blood of 1234 sacrificed in the name of Xibaqua", "vaal"],
      ["Carved to glorify 2000 new faithful converted by High Templar Maxarius", "templar"],
      ["Commanded leadership over 10000 warriors under Kaom", "karui"],
      ["Commissioned 100000 coins to commemorate Cadiro", "eternal"],
      ["Denoted service of 500 dekhara in the akhara of Balbala", "maraketh"],
      ["Remembrancing 300 songworthy deeds by the line of Uhtred", "kalguur"],
      ["Subjugating 50 souls in the thrall of Tecrod", "abyss_murderous"],
      ["Binding 40 souls to phylacteries to sustain Zorath", "abyss_special"],
    ];
    for (const [line, type] of cases) {
      expect(conquerorType("poe1", jewel("Some Jewel", line))).toBe(type);
    }
  });

  it("reads the PoE 2 conqueror types of upstream `conquerorList`", () => {
    const kalguur = "Remembrancing 1234 songworthy deeds by the line of Olroth";
    const abyss = "Glorifying the defilement of 4000 souls in tribute to Kulemak";

    expect(conquerorType("poe2", jewel("Heroic Tragedy", kalguur))).toBe("kalguur");
    expect(conquerorType("poe2", jewel("Undying Hate", abyss))).toBe("abyss");
  });

  it("gives no type without a known conqueror", () => {
    expect(conquerorType("poe2", "Grand Spectrum\nRuby")).toBeUndefined();
    const unknown = "Remembrancing 1234 songworthy deeds by the line of Nobody";

    expect(conquerorType("poe2", jewel("Heroic Tragedy", unknown))).toBeUndefined();
    // `Olroth` is a PoE 2 conqueror only.
    const poe2Only = "Remembrancing 1234 songworthy deeds by the line of Olroth";

    expect(conquerorType("poe1", jewel("Heroic Tragedy", poe2Only))).toBeUndefined();
  });
});
