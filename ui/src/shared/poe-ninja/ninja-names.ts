import type { Game } from "../../backend/types";

const SUPPORT_SUFFIX = " Support";

/**
 * The in-game name of a support gem, which poe.ninja uses. `PoE` 1 support gems end with
 * " Support" in game, but `name_spec` drops it. Assumption, not verified on poe.ninja: `PoE` 2
 * support gems have no suffix.
 */
function poeNinjaSupportName(game: Game, nameSpec: string): string {
  if (game === "poe2" || nameSpec.endsWith(SUPPORT_SUFFIX)) {
    return nameSpec;
  }
  return `${nameSpec}${SUPPORT_SUFFIX}`;
}

// A relic is a unique item with other art, so poe.ninja lists it by its unique name.
const UNIQUE_NAME = /^Rarity:[^\S\n]*(?:UNIQUE|RELIC)[^\S\n]*$\s*^(?<name>\S.*)$/imu;

/** The name of a unique item from its item text. `undefined` for other rarities. */
function uniqueItemName(raw: string): string | undefined {
  return UNIQUE_NAME.exec(raw)?.groups?.["name"]?.trim();
}

export { poeNinjaSupportName, uniqueItemName };
