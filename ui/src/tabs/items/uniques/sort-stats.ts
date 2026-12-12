// Stats that sort the unique items and the crafting affixes, in the order of upstream
// (`data.powerStatList`).

import type { FilterOption } from "./unique-filters";
import type { Game } from "../../../backend/types";
import { POWER_STATS } from "../../../stats/power-stat-list";

function statOptions(game: Game, first: string, prefix: string): readonly FilterOption<string>[] {
  const options = [{ label: first, value: "" }];
  for (const [label, poe1, poe2] of POWER_STATS) {
    const value = { poe1, poe2 }[game];
    if (value !== "") {
      options.push({ label: `${prefix}${label}`, value });
    }
  }
  return options;
}

/** The choices of the sort drop-down. The first one sorts by name. */
const SORT_OPTIONS: Readonly<Record<Game, readonly FilterOption<string>[]>> = {
  poe1: statOptions("poe1", "Sort by Name", "Sort by "),
  poe2: statOptions("poe2", "Sort by Name", "Sort by "),
};

/** The choices of the modifier sort of the affix list (`buildModSortList`). */
const MOD_SORT_OPTIONS: Readonly<Record<Game, readonly FilterOption<string>[]>> = {
  poe1: statOptions("poe1", "Default", ""),
  poe2: statOptions("poe2", "Default", ""),
};

export { MOD_SORT_OPTIONS, SORT_OPTIONS };
