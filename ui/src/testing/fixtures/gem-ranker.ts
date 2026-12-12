import type { Game } from "../../backend/types";
import type { GemRanker } from "../../tabs/skills/ranking/format-rank";
import { NEW_TAB_VISIBILITY } from "../../tabs/skills/ranking/format-rank";
import { createMockClient } from "../../backend/mock-backend";

const INITIAL_REVISION = 0;

/**
 * A gem ranker for components that a test renders without ranking. Its mock client has no
 * build, so each request fails.
 */
function stubRanker(game: Game): GemRanker {
  return {
    buildRevision: INITIAL_REVISION,
    game,
    rank: createMockClient().rankGems,
    visibility: NEW_TAB_VISIBILITY,
  };
}

export { stubRanker };
