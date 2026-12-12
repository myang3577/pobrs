// The item ID reads clearer as a literal.

import type { BuildView, Game } from "../../backend/types";
import { demoBuild } from "../../backend/mock-demo";

/** ID of the crown of `buildWithCrown`. */
const CROWN_ID = 90;

/** The demo build with a crown in the helmet slot that grants Envy, before its groups change. */
function buildWithCrown(game: Game): BuildView {
  const build = demoBuild(game, true);
  const [first] = build.items;
  if (first === undefined) {
    throw new Error("the demo build has no item");
  }
  const crown = {
    ...first,
    id: CROWN_ID,
    raw: "Rarity: RARE\nCold Crown\nIron Crown\nGrants Level 20 Envy",
    slot: "Helmet",
    title: "Cold Crown, Iron Crown",
  };
  return { ...build, items: [...build.items, crown] };
}

export { CROWN_ID, buildWithCrown };
