import type { Game } from "../backend/types";

/** Display names of the games. */
const GAME_LABELS: Readonly<Record<Game, string>> = {
  poe1: "PoE 1",
  poe2: "PoE 2",
};

/** Both games, in switcher order. */
const GAMES: readonly Game[] = ["poe1", "poe2"];

export { GAME_LABELS, GAMES };
