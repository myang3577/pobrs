// Tooltip coordinates change on every hover.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import "./monster-tooltip.css";
import type { Game } from "../../../../backend/types";
import type { HoveredRow } from "./use-hovered-monster";
import type { JSX } from "react";
import type { MonsterOption } from "../../../../backend/types/skill-choices";
import { monsterTooltipLines } from "./monster-tooltip";
import { withKeys } from "../../../with-keys";

interface MonsterTooltipProps {
  readonly game: Game;
  readonly monsters: readonly MonsterOption[];
  readonly hovered: HoveredRow | undefined;
}

/** Hover tooltip of a monster row (`MinionListControl:AddValueTooltip`). */
function MonsterTooltip({ game, monsters, hovered }: MonsterTooltipProps): JSX.Element | undefined {
  const monster = hovered && monsters.find((candidate) => candidate.id === hovered.id);
  if (hovered === undefined || monster === undefined) {
    return undefined;
  }
  const rows = withKeys(monsterTooltipLines(monster, game), (line) => `${line.kind}:${line.text}`);
  return (
    <div
      className="monster-tooltip"
      role="tooltip"
      style={{ left: hovered.left, top: hovered.top }}
    >
      {rows.map(({ item: line, key }: Readonly<(typeof rows)[number]>) => (
        <div key={key} className={`monster-tooltip-${line.kind}`}>
          {line.text}
        </div>
      ))}
    </div>
  );
}

export { MonsterTooltip };
