import type { PowerStat } from "../../../../../backend/types";
import type { RankAnointsFn } from "./use-anoint-ranking";
import { useState } from "react";

/**
 * Equipped slot of the item that `rank_anoints` replaces. The backend ranks candidates on the
 * equipped amulet of the active item set only.
 */
const RANKED_ANOINT_SLOT = "Amulet";

/** Ranking toggle and compared stat of the anoint picker. */
interface AnointRankSettings {
  readonly enabled: boolean;
  readonly stat: PowerStat;
}

/** Anoint impact ranking for the item in an editor. */
interface AnointRanking {
  readonly rank: RankAnointsFn;
  readonly settings: AnointRankSettings;
  readonly onSettingsChange: (settings: AnointRankSettings) => void;
}

type AnointRankSettingsState = readonly [
  AnointRankSettings,
  (settings: AnointRankSettings) => void,
];

const DEFAULT_ANOINT_RANK_SETTINGS: AnointRankSettings = { enabled: false, stat: "combined_dps" };

/**
 * Anoint ranking settings owned above the item editors. Applying an anoint changes the item text,
 * which remounts the editor, so the settings must live outside it.
 */
function useAnointRankSettings(): AnointRankSettingsState {
  return useState(DEFAULT_ANOINT_RANK_SETTINGS);
}

/**
 * Ranking for the item in `equippedSlot` (`null` for an unequipped item). Only the equipped amulet
 * gets a ranking: the deltas of every other item would describe a change to the amulet.
 */
function anointRankingFor(
  equippedSlot: string | null,
  rank: RankAnointsFn | undefined,
  settingsState: AnointRankSettingsState | undefined,
): AnointRanking | undefined {
  if (equippedSlot !== RANKED_ANOINT_SLOT || rank === undefined || settingsState === undefined) {
    return undefined;
  }
  const [settings, onSettingsChange] = settingsState;
  return { onSettingsChange, rank, settings };
}

export { DEFAULT_ANOINT_RANK_SETTINGS, anointRankingFor, useAnointRankSettings };
export type { AnointRankSettings, AnointRankSettingsState, AnointRanking };
