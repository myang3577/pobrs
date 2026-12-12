// Stats that sort the unique items, in the order of upstream (`data.powerStatList`).

import type { FilterOption } from "./unique-filters";
import type { Game } from "../../../backend/types";
import { POWER_STATS } from "../../../stats/power-stat-list";

function statOptions(game: Game): readonly FilterOption<string>[] {
  const options = [{ label: "Sort by Name", value: "" }];
  for (const [label, poe1, poe2] of POWER_STATS) {
    const value = { poe1, poe2 }[game];
    if (value !== "") {
      options.push({ label: `Sort by ${label}`, value });
    }
  }
  return options;
}

/** The choices of the sort drop-down. The first one sorts by name. */
const SORT_OPTIONS: Readonly<Record<Game, readonly FilterOption<string>[]>> = {
  poe1: statOptions("poe1"),
  poe2: statOptions("poe2"),
};

export { SORT_OPTIONS };
