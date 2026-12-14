// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import type { MonsterOption } from "../../../backend/types/skill-choices";
import { MonsterTooltip } from "./tooltip/MonsterTooltip";
import { useHoveredMonster } from "./tooltip/use-hovered-monster";

interface MonsterChoiceListProps {
  readonly game: Game;
  readonly monsters: readonly MonsterOption[];
  readonly selectedId: string | undefined;
  readonly onSelect: (id: string) => void;
  readonly onAdd: (id: string) => void;
}

/** Source list of available monsters in Column 2 (`MinionSearchListControl`). */
function MonsterChoiceList({
  game,
  monsters,
  selectedId,
  onSelect,
  onAdd,
}: MonsterChoiceListProps): JSX.Element {
  const { hovered, rowHandlers } = useHoveredMonster();
  return (
    <>
      <ul className="monster-library-list" aria-label="Available monsters">
        {monsters.map((monster) => {
          const isSelected = monster.id === selectedId;
          let itemClass = "";
          if (isSelected) {
            itemClass = "selected";
          }
          return (
            <li key={monster.id} className={itemClass}>
              <button
                type="button"
                className="monster-row-button"
                aria-pressed={isSelected}
                {...rowHandlers(monster.id)}
                onClick={() => {
                  onSelect(monster.id);
                }}
                onDoubleClick={() => {
                  onAdd(monster.id);
                }}
              >
                {monster.name}
              </button>
            </li>
          );
        })}
      </ul>
      <MonsterTooltip game={game} monsters={monsters} hovered={hovered} />
    </>
  );
}

export { MonsterChoiceList };
