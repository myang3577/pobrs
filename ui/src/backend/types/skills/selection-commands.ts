// Queries used by the gem selection control.

import type { GemOption, GemRankingResult, RankGemsInput } from "../gems";
import type { Game } from "../index";

interface GemSelectionCommands {
  /** The gems of the game, sorted by name. Empty when its data is not loaded. */
  listGems: (game: Game) => Promise<readonly GemOption[]>;
  /** The stat change of adding each compatible support gem to a skill group. */
  rankGems: (input: RankGemsInput) => Promise<GemRankingResult>;
  /** The level that a gem takes when a gem slot chooses it (`ProcessGemLevel`). */
  getChosenGemLevel: (gemId: string) => Promise<number>;
}

export type { GemSelectionCommands };
