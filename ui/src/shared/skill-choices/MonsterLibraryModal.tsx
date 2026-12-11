// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, and one read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game, IpcClient } from "../../backend/types";
import { gameListNotice, noticeRole, useGameList } from "../../tabs/use-game-list";
import { useCallback, useMemo, useState } from "react";
import { ChosenMonsters } from "./ChosenMonsters";
import type { JSX } from "react";
import { Modal } from "../../header/modals/Modal";
import { MonsterChoiceList } from "./MonsterChoiceList";
import type { MonsterFilter } from "./monster-filter";
import { MonsterFilterControls } from "./MonsterFilterControls";
import type { MonsterLibrary } from "../../backend/types/skill-choices";
import { filterMonsters } from "./monster-filter";

const INITIAL_FILTER: MonsterFilter = {
  category: "all",
  corpsesOnly: false,
  query: "",
  showAll: false,
};

const TITLES: Readonly<Record<MonsterLibrary, string>> = {
  beasts: "Beast Library",
  spectres: "Spectre Library",
};

interface MonsterLibraryModalProps {
  readonly game: Game;
  readonly library: MonsterLibrary;
  /** Monsters of the library of the build. */
  readonly ids: readonly string[];
  readonly listMonsters: IpcClient["listMonsters"];
  /** Resolves to the error message, or to `undefined` when the build has the monsters. */
  readonly onSave: (ids: readonly string[]) => Promise<string | undefined>;
  readonly onClose: () => void;
}

/** The monsters that the player raises or tames: the list of the build and the ones to add. */
function MonsterLibraryModal({
  game,
  library,
  ids,
  listMonsters,
  onSave,
  onClose,
}: MonsterLibraryModalProps): JSX.Element {
  const load = useCallback(
    async (wanted: Game) => listMonsters(wanted, library),
    [library, listMonsters],
  );
  const monsters = useGameList(load, game, { enabled: true, loaded: true });
  const [chosen, setChosen] = useState(ids);
  const [filter, setFilter] = useState(INITIAL_FILTER);
  const [error, setError] = useState<string>();
  const [saving, setSaving] = useState(false);
  const shown = useMemo(
    () => filterMonsters(monsters.items, filter).filter(({ id }) => !chosen.includes(id)),
    [chosen, filter, monsters.items],
  );
  const notice = gameListNotice(monsters, "monsters");

  async function save(): Promise<void> {
    setSaving(true);
    const failure = await onSave(chosen);
    setSaving(false);
    setError(failure);
    if (failure === undefined) {
      onClose();
    }
  }

  return (
    <Modal title={TITLES[library]} onClose={onClose}>
      <h3>In Build</h3>
      <ChosenMonsters ids={chosen} monsters={monsters.items} onChange={setChosen} />
      <h3>Monsters</h3>
      <MonsterFilterControls game={game} library={library} filter={filter} onChange={setFilter} />
      {notice !== undefined && (
        <p className="muted" role={noticeRole(monsters)}>
          {notice}
        </p>
      )}
      {monsters.items.length > 0 && shown.length === 0 && (
        <p className="muted">No matching monsters.</p>
      )}
      <MonsterChoiceList
        monsters={shown}
        library={library}
        onAdd={(id) => {
          setChosen([...chosen, id]);
        }}
      />
      {library === "spectres" && game === "poe1" && (
        <p className="muted">
          Spectres in your library must be assigned to an active Raise Spectre gem for their buffs
          and curses to apply.
        </p>
      )}
      {error !== undefined && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="modal-actions">
        <button
          type="button"
          disabled={saving}
          onClick={() => {
            void save();
          }}
        >
          Save
        </button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { MonsterLibraryModal };
