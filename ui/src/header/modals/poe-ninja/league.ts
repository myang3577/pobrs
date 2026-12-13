import type { Game } from "../../../backend/types";

const STORAGE_PREFIX = "pobrs.poeNinjaLeague";

// The league slug is the path segment after `builds/`, as in
// `https://poe.ninja/poe2/builds/vaal?class=Abyssal+Lich`.
const BUILDS_URL = /^\s*https?:\/\/(?:www\.)?poe\.ninja\/(?:poe2\/)?builds\/(?<slug>[^/?#\s]+)/iu;

/** The league slug of a pasted poe.ninja builds URL. Other text is the slug as typed. */
function leagueSlug(input: string): string {
  return BUILDS_URL.exec(input)?.groups?.["slug"] ?? input;
}

function storageKey(game: Game): string {
  return `${STORAGE_PREFIX}.${game}`;
}

/** The last league of `game` that the user entered. Empty when there is none. */
function readLeague(game: Game): string {
  try {
    return localStorage.getItem(storageKey(game)) ?? "";
  } catch {
    return "";
  }
}

/** Remembers the league of `game`. A full or unavailable storage forgets it. */
function writeLeague(game: Game, league: string): void {
  try {
    localStorage.setItem(storageKey(game), league);
  } catch {
    // The league is only a convenience, so the dialog works without it.
  }
}

export { leagueSlug, readLeague, writeLeague };
