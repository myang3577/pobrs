// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game, IpcClient } from "../../../backend/types";
import { useMonsterCatalog, useMonsterSelection } from "./use-monster-catalog";
import { AvailableMonstersColumn } from "./AvailableMonstersColumn";
import { ChosenMonsters } from "./ChosenMonsters";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import type { MonsterLibrary } from "../../../backend/types/skill-choices";
import { MonsterStatsPanel } from "./MonsterStatsPanel";
import { useState } from "react";

const TITLES: Readonly<Record<MonsterLibrary, string>> = {
  beasts: "Beast Library",
  spectres: "Spectre Library",
};

function noteText(library: MonsterLibrary): string {
  if (library === "beasts") {
    return "Beasts in your Library must be assigned to an active Companion gem for their buffs and curses to activate";
  }
  return "Spectres in your Library must be assigned to an active Raise Spectre gem for their buffs and curses to activate";
}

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

/**
 * Three-column Monster Library popup matching upstream `OpenSpectreLibrary`
 * (`Build.lua:1690-2023` PoE 1, `Build.lua:1690-2024` PoE 2).
 */
function MonsterLibraryModal({
  game,
  library,
  ids,
  listMonsters,
  onSave,
  onClose,
}: MonsterLibraryModalProps): JSX.Element {
  const { catalog, loading, error: loadError } = useMonsterCatalog(listMonsters, game, library);
  const selection = useMonsterSelection(ids, catalog, { game, library });
  const [saveError, setSaveError] = useState<string>();
  const [saving, setSaving] = useState(false);

  async function save(): Promise<void> {
    setSaving(true);
    const failure = await onSave(selection.chosen);
    setSaving(false);
    setSaveError(failure);
    if (failure === undefined) {
      onClose();
    }
  }

  return (
    <Modal title={TITLES[library]} className="modal-monster-library" onClose={onClose}>
      <div className="monster-library-columns">
        <ChosenMonsters
          game={game}
          library={library}
          ids={selection.chosen}
          monsters={catalog.monsters}
          selectedId={selection.selectedChosenId}
          onSelect={selection.handleSelectChosen}
          onRemove={selection.handleRemoveMonster}
        />
        <AvailableMonstersColumn
          game={game}
          library={library}
          monsters={selection.shown}
          filter={selection.filter}
          selectedId={selection.selectedSourceId}
          canAdd={selection.canAdd}
          loading={loading}
          loadError={loadError}
          onFilterChange={selection.handleFilterChange}
          onSelect={selection.handleSelectSource}
          onAdd={selection.handleAddMonster}
        />
        <MonsterStatsPanel
          game={game}
          monster={selection.inspectedMonster}
          catalog={catalog}
          gemLevel={selection.gemLevel}
          onGemLevelChange={selection.handleGemLevelChange}
        />
      </div>
      <p className="muted monster-library-note">{noteText(library)}</p>
      {saveError !== undefined && (
        <p className="error" role="alert">
          {saveError}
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
