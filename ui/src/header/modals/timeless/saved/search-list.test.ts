import { describe, expect, it } from "vitest";
import { searchListFilters, searchListText, validFilter } from "./search-list";
import type { TimelessModOption } from "../../../../backend/types";

const GLORIOUS_VANITY = 1;
const SECOND_COLUMN = 7;
const NO_NUMBER = 1;
const HEX_WEIGHT = 16;
const TENTH = 0.1;
const TWO_TENTHS = 0.2;
const LETHAL_PRIDE = 2;

function mod(id: string, isReplacement: boolean): TimelessModOption {
  return { id, is_replacement: isReplacement, name: id, stat_lines: [] };
}

const MODS = [
  mod("total_strength", false),
  mod("karui_notable_add_strength", false),
  mod("karui_notable_strength", true),
  mod("vaal_notable_life", true),
];

describe("the search lists of upstream's timeless finder", () => {
  it("reads and writes upstream's rows unchanged", () => {
    const text = "karui_notable_strength, 1, 0, 0\ntotal_strength, 2.5, 0.001, required";
    const filters = searchListFilters(text, MODS, LETHAL_PRIDE);
    expect(filters).toStrictEqual([
      { min_weight: 0, mod_id: "karui_notable_strength", second_weight: 0, weight: 1 },
      { min_weight: "required", mod_id: "total_strength", second_weight: 0.001, weight: 2.5 },
    ]);
    expect(searchListText(filters, [])).toBe(text);
  });

  it("splits rows at line ends, commas, and spaces, as `parseSearchList`", () => {
    const text =
      "\r\n karui_notable_strength 3,,4\t250\n\nunknown_id, 1, 1, 1\nkarui_notable_strength";
    expect(searchListFilters(text, MODS, LETHAL_PRIDE)).toStrictEqual([
      { min_weight: 250, mod_id: "karui_notable_strength", second_weight: 4, weight: 3 },
    ]);
  });

  it("reads a column that is not a number as `searchSingleSocket` does", () => {
    // A passive with fixed values falls back to the second weight, then 1.
    const fixed = searchListFilters(
      `karui_notable_strength, x, ${SECOND_COLUMN}\nkarui_notable_add_strength, x`,
      MODS,
      LETHAL_PRIDE,
    );
    expect(fixed.map((filter) => filter.weight)).toStrictEqual([SECOND_COLUMN, NO_NUMBER]);
    // Others take 0.001; `required` is 0 and makes the row required.
    const rolled = searchListFilters("vaal_notable_life, required, x", MODS, GLORIOUS_VANITY);
    expect(rolled).toStrictEqual([
      { min_weight: "required", mod_id: "vaal_notable_life", second_weight: 0.001, weight: 0 },
    ]);
    const [hex] = searchListFilters("total_strength, 0x10", MODS, LETHAL_PRIDE);
    expect(hex?.weight).toBe(HEX_WEIGHT);
  });

  it("keeps the later weights and the stricter minimum of a passive in two rows", () => {
    const text = "karui_notable_strength, 1, 0, 5\nkarui_notable_strength, 2, 0, 1";
    expect(searchListFilters(text, MODS, LETHAL_PRIDE)).toStrictEqual([
      { min_weight: 5, mod_id: "karui_notable_strength", second_weight: 0, weight: 2 },
    ]);
  });

  it("writes numbers as Lua's `tostring`", () => {
    const filter = { min_weight: 0, mod_id: "karui_notable_strength", second_weight: 0 };
    expect(searchListText([{ ...filter, weight: TENTH + TWO_TENTHS }], [])).toBe(
      "karui_notable_strength, 0.3, 0, 0",
    );
    expect(searchListText([], [])).toBe("");
  });

  it("accepts finite signed weights and a nonnegative minimum", () => {
    const filter = { min_weight: 0, mod_id: "karui_notable_strength", second_weight: -1 };
    expect(validFilter({ ...filter, weight: -1 })).toBe(true);
    expect(validFilter({ ...filter, weight: Number.NEGATIVE_INFINITY })).toBe(false);
    expect(validFilter({ ...filter, min_weight: -1, weight: 1 })).toBe(false);
    expect(validFilter({ ...filter, min_weight: "required", weight: 1 })).toBe(true);
  });
});
