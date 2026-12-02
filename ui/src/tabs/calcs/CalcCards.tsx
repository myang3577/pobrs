// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, StatMap } from "../../backend/types";
import type { BaselineStats } from "../../stats/stat-delta";
import { CALC_CARDS } from "./calc-cards";
import { CalcCardView } from "./CalcCardView";
import type { JSX } from "react";

interface CalcCardsProps {
  readonly game: Game;
  readonly stats: StatMap;
  readonly baseline?: BaselineStats | undefined;
}

/** Structured breakdown cards of the offence, defence, and survivability stats. */
function CalcCards({ game, stats, baseline }: CalcCardsProps): JSX.Element {
  return (
    <div className="calc-cards">
      {CALC_CARDS.map((card) => (
        <CalcCardView key={card.title} card={card} game={game} stats={stats} baseline={baseline} />
      ))}
    </div>
  );
}

export { CalcCards };
