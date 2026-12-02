/** Supported Path of Exile game variants. */
type Game = "poe1" | "poe2";

/** Static metadata for a game engine target. */
interface GameInfo {
  readonly game: Game;
  readonly target_tree_version: string;
  readonly upstream_repo: string;
}

/** Snapshot of unified application state. */
interface AppStatus {
  readonly active_game: Game;
  readonly poe1: GameInfo;
  readonly poe2: GameInfo;
}

/** Default initial status used before desktop IPC responds or in browser preview mode. */
function createDefaultStatus(activeGame: Game = "poe1"): AppStatus {
  return {
    active_game: activeGame,
    poe1: {
      game: "poe1",
      target_tree_version: "3_30",
      upstream_repo: "PathOfBuildingCommunity/PathOfBuilding",
    },
    poe2: {
      game: "poe2",
      target_tree_version: "0_5",
      upstream_repo: "PathOfBuildingCommunity/PathOfBuilding-PoE2",
    },
  };
}

/** Switches the active game immutably in a status snapshot. */
function selectGame(status: AppStatus, game: Game): AppStatus {
  return {
    ...status,
    active_game: game,
  };
}

export { createDefaultStatus, selectGame };
export type { AppStatus, Game, GameInfo };
