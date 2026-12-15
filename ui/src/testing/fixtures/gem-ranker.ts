import type { Game, GemOption } from "../../backend/types";
import type { GemRanker } from "../../tabs/skills/ranking/format-rank";
import type { GemSlotSource } from "../../tabs/skills/gem-select/GemNameCell";
import { NEW_TAB_VISIBILITY } from "../../tabs/skills/ranking/format-rank";
import { createMockClient } from "../../backend/mock-backend";
import { vi } from "vitest";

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

/** The gem comboboxes of a group of `gems`, with a gem choice that succeeds and does nothing. */
function stubGemSlotSource(game: Game, gems: readonly GemOption[] = []): GemSlotSource {
  return {
    gems: { error: undefined, items: gems, status: "ready" },
    onChooseGem: vi.fn<GemSlotSource["onChooseGem"]>().mockResolvedValue(true),
    ranker: stubRanker(game),
  };
}

export { stubGemSlotSource, stubRanker };
