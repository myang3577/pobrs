// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { MonsterOption } from "../../backend/types/skill-choices";

interface ChosenMonstersProps {
  readonly ids: readonly string[];
  readonly monsters: readonly MonsterOption[];
  readonly onChange: (ids: readonly string[]) => void;
}

const NONE = 0;

/** The monsters of a library of the build. */
function ChosenMonsters({ ids, monsters, onChange }: ChosenMonstersProps): JSX.Element {
  return (
    <ul className="builds-list" aria-label="Monsters in build">
      {ids.length === NONE && <li className="muted">None</li>}
      {ids.map((id) => {
        const name = monsters.find((monster) => monster.id === id)?.name ?? id;
        return (
          <li key={id}>
            <span>{name}</span>
            <button
              type="button"
              aria-label={`Remove ${name}`}
              onClick={() => {
                onChange(ids.filter((other) => other !== id));
              }}
            >
              Remove
            </button>
          </li>
        );
      })}
    </ul>
  );
}

export { ChosenMonsters };
