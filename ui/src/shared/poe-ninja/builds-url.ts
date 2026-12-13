import type { Game } from "../../backend/types";

/** A search of the poe.ninja builds page. Each list is one query parameter. */
interface PoeNinjaSearch {
  readonly game: Game;
  /** The league slug of poe.ninja, for example `settlers`. */
  readonly league: string;
  /** Ascendancy or base class names. */
  readonly classes: readonly string[];
  /** Active and support gem names, as poe.ninja names them. */
  readonly skills: readonly string[];
  readonly keystones: readonly string[];
  /** Unique item names. */
  readonly items: readonly string[];
}

type PoeNinjaUrlResult =
  | { readonly ok: true; readonly url: string }
  | { readonly ok: false; readonly error: "empty-league" };

const BUILDS_PAGES: Readonly<Record<Game, string>> = {
  poe1: "https://poe.ninja/builds/",
  poe2: "https://poe.ninja/poe2/builds/",
};

const NO_VALUES = 0;

/** The query parameters in the order of the URLs of poe.ninja. */
function queryParams(search: PoeNinjaSearch): readonly (readonly [string, readonly string[]])[] {
  return [
    ["class", search.classes],
    ["skills", search.skills],
    ["items", search.items],
    ["keystones", search.keystones],
  ];
}

/** The poe.ninja builds page that shows the builds of `search`. */
function poeNinjaBuildsUrl(search: PoeNinjaSearch): PoeNinjaUrlResult {
  const league = search.league.trim();
  if (league === "") {
    return { error: "empty-league", ok: false };
  }
  const page = `${BUILDS_PAGES[search.game]}${encodeURIComponent(league)}`;
  const params = queryParams(search)
    .filter(([, values]) => values.length > NO_VALUES)
    .map(
      ([name, values]) => `${name}=${values.map((value) => encodeURIComponent(value)).join(",")}`,
    );
  if (params.length === NO_VALUES) {
    return { ok: true, url: page };
  }
  return { ok: true, url: `${page}?${params.join("&")}` };
}

export { poeNinjaBuildsUrl };
export type { PoeNinjaSearch };
