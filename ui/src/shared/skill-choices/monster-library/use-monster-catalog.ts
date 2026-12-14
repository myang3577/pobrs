// State and catalog loading for the three-column Monster Library popup.

import type { Game, IpcClient } from "../../../backend/types";
import { INITIAL_MONSTER_FILTER, filterMonsters } from "./monster-filter";
import type {
  MonsterLibrary,
  MonsterLibraryCatalog,
  MonsterOption,
} from "../../../backend/types/skill-choices";
import { useEffect, useMemo, useState } from "react";
import { DEFAULT_GEM_LEVEL } from "./monster-stats";
import type { MonsterFilter } from "./monster-filter";
import { errorMessage } from "../../../backend/ipc";

const EMPTY_CATALOG: MonsterLibraryCatalog = {
  es_ratio: 40,
  level_tables: [],
  monsters: [],
};

interface CatalogState {
  readonly catalog: MonsterLibraryCatalog;
  readonly loading: boolean;
  readonly error: string | undefined;
}

/** Fetches `listMonsters(game, library)` when the Monster Library modal mounts or switches game. */
function useMonsterCatalog(
  listMonsters: IpcClient["listMonsters"],
  game: Game,
  library: MonsterLibrary,
): CatalogState {
  const [state, setState] = useState<CatalogState>({
    catalog: EMPTY_CATALOG,
    error: undefined,
    loading: true,
  });

  useEffect(() => {
    let active = true;
    async function load(): Promise<void> {
      try {
        const catalog = await listMonsters(game, library);
        if (active) {
          setState({ catalog, error: undefined, loading: false });
        }
      } catch (error) {
        if (active) {
          setState({ catalog: EMPTY_CATALOG, error: errorMessage(error), loading: false });
        }
      }
    }
    void load();
    return (): void => {
      active = false;
    };
  }, [game, library, listMonsters]);

  return state;
}

interface MonsterSelectionState {
  readonly chosen: readonly string[];
  readonly filter: MonsterFilter;
  readonly selectedChosenId: string | undefined;
  readonly selectedSourceId: string | undefined;
  readonly inspectedMonster: MonsterOption | undefined;
  readonly gemLevel: string;
  readonly shown: readonly MonsterOption[];
  readonly canAdd: boolean;
  readonly handleFilterChange: (filter: MonsterFilter) => void;
  readonly handleGemLevelChange: (text: string) => void;
  readonly handleSelectChosen: (id: string) => void;
  readonly handleSelectSource: (id: string) => void;
  readonly handleAddMonster: (id: string) => void;
  readonly handleRemoveMonster: (id: string) => void;
}

interface DraftState {
  readonly chosen: readonly string[];
  readonly filter: MonsterFilter;
  readonly selectedChosenId: string | undefined;
  readonly selectedSourceId: string | undefined;
  readonly inspectedId: string | undefined;
  readonly gemLevel: string;
}

/** Draft selection, filter, and inspected-minion state of `MonsterLibraryModal`. */
function useMonsterSelection(
  initialIds: readonly string[],
  catalog: MonsterLibraryCatalog,
  options: { readonly game: Game; readonly library: MonsterLibrary },
): MonsterSelectionState {
  const [draft, setDraft] = useState<DraftState>({
    chosen: initialIds,
    filter: INITIAL_MONSTER_FILTER,
    gemLevel: String(DEFAULT_GEM_LEVEL),
    inspectedId: undefined,
    selectedChosenId: undefined,
    selectedSourceId: undefined,
  });
  const shown = useMemo(
    () =>
      filterMonsters(catalog.monsters, draft.filter, {
        esRatio: catalog.es_ratio,
        game: options.game,
        library: options.library,
      }),
    [catalog.es_ratio, catalog.monsters, draft.filter, options.game, options.library],
  );
  const canAdd =
    draft.selectedSourceId !== undefined &&
    shown.some((monster) => monster.id === draft.selectedSourceId) &&
    !draft.chosen.includes(draft.selectedSourceId);

  return {
    canAdd,
    chosen: draft.chosen,
    filter: draft.filter,
    gemLevel: draft.gemLevel,
    handleAddMonster: (id) => {
      setDraft((prev) => {
        if (prev.chosen.includes(id)) {
          return prev;
        }
        return { ...prev, chosen: [...prev.chosen, id] };
      });
    },
    handleFilterChange: (filter) => {
      setDraft((prev) => ({ ...prev, filter }));
    },
    handleGemLevelChange: (gemLevel) => {
      setDraft((prev) => ({ ...prev, gemLevel }));
    },
    handleRemoveMonster: (id) => {
      setDraft((prev) => {
        let nextSelected = prev.selectedChosenId;
        if (nextSelected === id) {
          nextSelected = undefined;
        }
        return {
          ...prev,
          chosen: prev.chosen.filter((other) => other !== id),
          selectedChosenId: nextSelected,
        };
      });
    },
    handleSelectChosen: (id) => {
      setDraft((prev) => ({ ...prev, inspectedId: id, selectedChosenId: id }));
    },
    handleSelectSource: (id) => {
      setDraft((prev) => ({ ...prev, inspectedId: id, selectedSourceId: id }));
    },
    inspectedMonster: catalog.monsters.find((monster) => monster.id === draft.inspectedId),
    selectedChosenId: draft.selectedChosenId,
    selectedSourceId: draft.selectedSourceId,
    shown,
  };
}

export { useMonsterCatalog, useMonsterSelection };
