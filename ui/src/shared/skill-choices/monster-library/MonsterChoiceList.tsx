// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { MonsterOption } from "../../../backend/types/skill-choices";

interface MonsterChoiceListProps {
  readonly monsters: readonly MonsterOption[];
  readonly selectedId: string | undefined;
  readonly onSelect: (id: string) => void;
  readonly onAdd: (id: string) => void;
}

/** Source list of available monsters in Column 2 (`MinionSearchListControl`). */
function MonsterChoiceList({
  monsters,
  selectedId,
  onSelect,
  onAdd,
}: MonsterChoiceListProps): JSX.Element {
  return (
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
  );
}

export { MonsterChoiceList };
