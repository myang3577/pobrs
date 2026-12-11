// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, StatMap } from "../../../backend/types";
import type { BaselineStats } from "../../../stats/stat-delta";
import { CALC_CARDS } from "./calc-cards";
import { CalcCardView } from "./CalcCardView";
import type { JSX } from "react";
import type { StatSelection } from "../../../stats/StatRows";

interface CalcCardsProps {
  readonly game: Game;
  readonly stats: StatMap;
  readonly baseline?: BaselineStats | undefined;
  readonly selection?: StatSelection | undefined;
}

/** Structured breakdown cards of the offence, defence, and survivability stats. */
function CalcCards({ game, stats, baseline, selection }: CalcCardsProps): JSX.Element {
  return (
    <div className="calc-cards">
      {CALC_CARDS.map((card) => (
        <CalcCardView
          key={card.title}
          card={card}
          game={game}
          stats={stats}
          baseline={baseline}
          selection={selection}
        />
      ))}
    </div>
  );
}

export { CalcCards };
