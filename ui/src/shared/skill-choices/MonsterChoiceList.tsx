// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { MonsterLibrary, MonsterOption } from "../../backend/types/skill-choices";
import type { JSX } from "react";
import { MonsterDetails } from "./MonsterDetails";

const FIRST = 0;
const MAX_SHOWN = 100;

interface MonsterChoiceListProps {
  readonly monsters: readonly MonsterOption[];
  readonly library: MonsterLibrary;
  readonly onAdd: (id: string) => void;
}

/** The monsters that the user can add to a library of the build. */
function MonsterChoiceList({ monsters, library, onAdd }: MonsterChoiceListProps): JSX.Element {
  return (
    <>
      <ul className="gem-list" aria-label="Monsters to add">
        {monsters.slice(FIRST, MAX_SHOWN).map((monster) => (
          <li key={monster.id}>
            <button
              type="button"
              aria-label={`Add ${monster.name}`}
              onClick={() => {
                onAdd(monster.id);
              }}
            >
              {monster.name} <MonsterDetails monster={monster} library={library} />
            </button>
          </li>
        ))}
      </ul>
      {monsters.length > MAX_SHOWN && (
        <p className="muted">
          Showing {MAX_SHOWN} of {monsters.length} monsters. Refine the search.
        </p>
      )}
    </>
  );
}

export { MonsterChoiceList };
