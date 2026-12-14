// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { MonsterLibrary, MonsterOption } from "../../../backend/types/skill-choices";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { MonsterTooltip } from "./tooltip/MonsterTooltip";
import { useHoveredMonster } from "./tooltip/use-hovered-monster";

interface ChosenMonstersProps {
  readonly game: Game;
  readonly library: MonsterLibrary;
  readonly ids: readonly string[];
  readonly monsters: readonly MonsterOption[];
  readonly selectedId: string | undefined;
  readonly onSelect: (id: string) => void;
  readonly onRemove: (id: string) => void;
}

const LABELS: Readonly<Record<MonsterLibrary, string>> = {
  beasts: "Beasts in Build:",
  spectres: "Spectres in Build:",
};

/** Left column of the Monster Library (`MinionListControl` destination list). */
function ChosenMonsters({
  game,
  library,
  ids,
  monsters,
  selectedId,
  onSelect,
  onRemove,
}: ChosenMonstersProps): JSX.Element {
  const canRemove = selectedId !== undefined && ids.includes(selectedId);
  const { hovered, rowHandlers } = useHoveredMonster();
  return (
    <section className="monster-library-col" aria-label={LABELS[library]}>
      <div className="monster-library-col-head">
        <h3>{LABELS[library]}</h3>
        <button
          type="button"
          disabled={!canRemove}
          onClick={() => {
            if (canRemove) {
              onRemove(selectedId);
            }
          }}
        >
          Remove
        </button>
      </div>
      <ul className="monster-library-list" aria-label="Monsters in build">
        {ids.map((id) => {
          const name = monsters.find((monster) => monster.id === id)?.name ?? id;
          const isSelected = id === selectedId;
          let itemClass = "";
          if (isSelected) {
            itemClass = "selected";
          }
          return (
            <li key={id} className={itemClass}>
              <button
                type="button"
                className="monster-row-button"
                aria-pressed={isSelected}
                {...rowHandlers(id)}
                onClick={() => {
                  onSelect(id);
                }}
                onKeyDown={(event) => {
                  if (event.key === "Delete" || event.key === "Backspace") {
                    event.preventDefault();
                    onRemove(id);
                  }
                }}
              >
                {name}
              </button>
            </li>
          );
        })}
      </ul>
      <MonsterTooltip game={game} monsters={monsters} hovered={hovered} />
    </section>
  );
}

export { ChosenMonsters };
