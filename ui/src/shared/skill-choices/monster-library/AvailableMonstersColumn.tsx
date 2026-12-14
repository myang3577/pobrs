// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { MonsterLibrary, MonsterOption } from "../../../backend/types/skill-choices";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { MonsterChoiceList } from "./MonsterChoiceList";
import type { MonsterFilter } from "./monster-filter";
import { MonsterFilterControls } from "./MonsterFilterControls";
import { MonsterSearchControls } from "./MonsterSearchControls";

const AVAILABLE_LABELS: Readonly<Record<MonsterLibrary, string>> = {
  beasts: "Available Beasts:",
  spectres: "Available Spectres:",
};

interface AvailableMonstersColumnProps {
  readonly game: Game;
  readonly library: MonsterLibrary;
  readonly monsters: readonly MonsterOption[];
  readonly filter: MonsterFilter;
  readonly selectedId: string | undefined;
  readonly canAdd: boolean;
  readonly loading: boolean;
  readonly loadError: string | undefined;
  readonly onFilterChange: (filter: MonsterFilter) => void;
  readonly onSelect: (id: string) => void;
  readonly onAdd: (id: string) => void;
}

/** Middle column of the Monster Library (`MinionSearchListControl` + filter checkboxes). */
function AvailableMonstersColumn({
  game,
  library,
  monsters,
  filter,
  selectedId,
  canAdd,
  loading,
  loadError,
  onFilterChange,
  onSelect,
  onAdd,
}: AvailableMonstersColumnProps): JSX.Element {
  return (
    <section className="monster-library-col" aria-label={AVAILABLE_LABELS[library]}>
      <div className="monster-library-col-head">
        <h3>{AVAILABLE_LABELS[library]}</h3>
        <button
          type="button"
          disabled={!canAdd}
          onClick={() => {
            if (canAdd && selectedId !== undefined) {
              onAdd(selectedId);
            }
          }}
        >
          Add
        </button>
      </div>
      <MonsterSearchControls game={game} filter={filter} onChange={onFilterChange} />
      {loading && <p className="muted">Loading monsters...</p>}
      {loadError !== undefined && (
        <p className="banner error" role="alert">
          Could not load monsters: {loadError}
        </p>
      )}
      <MonsterChoiceList
        game={game}
        monsters={monsters}
        selectedId={selectedId}
        onSelect={onSelect}
        onAdd={onAdd}
      />
      <MonsterFilterControls
        game={game}
        library={library}
        filter={filter}
        onChange={onFilterChange}
      />
    </section>
  );
}

export { AvailableMonstersColumn };
