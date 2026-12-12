// The config options of the game of the compared builds.

import type { ConfigSection } from "../../../backend/types/config";
import type { Game } from "../../../backend/types";
import type { Workbench } from "../../../state/use-workbench";
import { useGameList } from "../../use-game-list";

/** The config options of `game`. Empty until they load. */
function useConfigCatalog(
  workbench: Pick<Workbench, "listConfigOptions" | "status">,
  game: Game,
): readonly ConfigSection[] {
  const loaded = workbench.status?.loaded_games.includes(game) ?? false;
  return useGameList(workbench.listConfigOptions, game, { enabled: true, loaded }).items;
}

export { useConfigCatalog };
