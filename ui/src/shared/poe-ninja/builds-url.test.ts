import { describe, expect, it } from "vitest";
import type { PoeNinjaSearch } from "./builds-url";
import { poeNinjaBuildsUrl } from "./builds-url";

const EMPTY_SEARCH: PoeNinjaSearch = {
  classes: [],
  game: "poe1",
  items: [],
  keystones: [],
  league: "settlers",
  skills: [],
};

describe(poeNinjaBuildsUrl, () => {
  it("links the PoE 1 builds page of the league without empty parameters", () => {
    expect(poeNinjaBuildsUrl(EMPTY_SEARCH)).toStrictEqual({
      ok: true,
      url: "https://poe.ninja/builds/settlers",
    });
  });

  it("links the PoE 2 builds page", () => {
    expect(
      poeNinjaBuildsUrl({
        ...EMPTY_SEARCH,
        classes: ["Abyssal Lich"],
        game: "poe2",
        league: "vaal",
      }),
    ).toStrictEqual({ ok: true, url: "https://poe.ninja/poe2/builds/vaal?class=Abyssal%20Lich" });
  });

  it("encodes each value, joins values with commas, and keeps the poe.ninja parameter order", () => {
    const search: PoeNinjaSearch = {
      ...EMPTY_SEARCH,
      classes: ["Necromancer"],
      items: ["The Covenant", "Ventor's Gamble"],
      keystones: ["Elemental Overload"],
      skills: ["Summon Raging Spirit", "Brutality Support"],
    };
    expect(poeNinjaBuildsUrl(search)).toStrictEqual({
      ok: true,
      url:
        "https://poe.ninja/builds/settlers?class=Necromancer" +
        "&skills=Summon%20Raging%20Spirit,Brutality%20Support" +
        "&items=The%20Covenant,Ventor's%20Gamble&keystones=Elemental%20Overload",
    });
  });

  it("encodes the commas and ampersands of a value so that they do not split it", () => {
    expect(poeNinjaBuildsUrl({ ...EMPTY_SEARCH, items: ["Rise, & Fall"] })).toStrictEqual({
      ok: true,
      url: "https://poe.ninja/builds/settlers?items=Rise%2C%20%26%20Fall",
    });
  });

  it("trims the league", () => {
    expect(poeNinjaBuildsUrl({ ...EMPTY_SEARCH, league: "  standard " })).toStrictEqual({
      ok: true,
      url: "https://poe.ninja/builds/standard",
    });
  });

  it("refuses an empty league", () => {
    expect(poeNinjaBuildsUrl({ ...EMPTY_SEARCH, league: "   " })).toStrictEqual({
      error: "empty-league",
      ok: false,
    });
  });
});
