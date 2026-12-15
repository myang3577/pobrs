// Inline handlers are idiomatic React.

// Props and DOM refs are mutable types that the rule rejects.

import type { Game, RareItemOption, UniqueItemOption } from "../../../backend/types";
import { useCallback, useRef, useState } from "react";
import { useDatabaseFindShortcut, usePoe2Stacked } from "./use-db-shortcuts";
import type { CharacterLimits } from "./unique-filters";
import type { DatabaseKind } from "./UniqueFilterBar";
import { DatabaseSelector } from "./DatabaseSelector";
import type { JSX } from "react";
import { UniqueItemPicker } from "./UniqueItemPicker";
import type { UniquePickerActions } from "./UniqueItemPicker";
import { useGameList } from "../../use-game-list";

interface UniqueBrowserProps extends UniquePickerActions {
  readonly game: Game;
  readonly loaded: boolean;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  readonly listRares: (game: Game) => Promise<readonly RareItemOption[]>;
  readonly listViscera?: ((game: Game) => Promise<readonly RareItemOption[]>) | undefined;
  readonly character: CharacterLimits;
  readonly disabled: boolean;
  readonly weaponSet?: number | undefined;
}

/** Rare templates and Viscera have no league, source, or requirements to filter by. */
function listedTemplate(item: RareItemOption): UniqueItemOption {
  return {
    ...item,
    base_lines: [],
    // oxlint-disable unicorn/no-null -- Fields absent on rare templates and viscera.
    league: null,
    req_dex: 0,
    req_int: 0,
    req_level: 0,
    req_str: 0,
    source: null,
    // oxlint-enable unicorn/no-null
  };
}

function effectiveDatabase(game: Game, selected: DatabaseKind): DatabaseKind {
  if (game === "poe2" && selected === "Viscera") {
    return "Unique";
  }
  return selected;
}

function useTemplateLists(
  props: Pick<UniqueBrowserProps, "game" | "listRares" | "listUniques" | "listViscera" | "loaded">,
  activeDb: DatabaseKind,
  stacked: boolean,
): {
  readonly rareList: ReturnType<typeof useGameList<UniqueItemOption>>;
  readonly uniqueList: ReturnType<typeof useGameList<UniqueItemOption>>;
  readonly visceraList: ReturnType<typeof useGameList<UniqueItemOption>>;
} {
  const { game, listRares, listUniques, listViscera, loaded } = props;
  const loadRares = useCallback(
    async (listedGame: Game) => {
      const items = await listRares(listedGame);
      return items.map((item) => listedTemplate(item));
    },
    [listRares],
  );
  const loadViscera = useCallback(
    async (listedGame: Game) => {
      if (listViscera === undefined) {
        return [];
      }
      const items = await listViscera(listedGame);
      return items.map((item) => listedTemplate(item));
    },
    [listViscera],
  );
  return {
    rareList: useGameList(loadRares, game, { enabled: stacked || activeDb === "Rare", loaded }),
    uniqueList: useGameList(listUniques, game, {
      enabled: stacked || activeDb === "Unique",
      loaded,
    }),
    visceraList: useGameList(loadViscera, game, {
      enabled: game === "poe1" && activeDb === "Viscera",
      loaded,
    }),
  };
}

/**
 * Always-open item databases below the build item list:
 * - PoE 1: "Import from:" drop-down with Uniques, Rare Templates, Viscera (`ItemsTab.lua:319-340`).
 * - PoE 2: "Import from:" with Uniques / Rare Templates buttons, or stacked when height >= 980
 *   (`ItemsTab.lua:383-417`).
 * - Ctrl+F focuses database search (`ItemsTab.lua:1565-1574` / PoE 2 `:1510-1515`).
 */
function UniqueBrowser(props: UniqueBrowserProps): JSX.Element {
  const { character, disabled, game, onAddToPool, onDirectEquip, onPick, weaponSet } = props;
  const [selected, setSelected] = useState<DatabaseKind>("Unique");
  const uniqueSearchRef = useRef<HTMLInputElement | null>(null);
  const rareSearchRef = useRef<HTMLInputElement | null>(null);
  const visceraSearchRef = useRef<HTMLInputElement | null>(null);
  const stacked = usePoe2Stacked(game === "poe2");
  const activeDb = effectiveDatabase(game, selected);
  const { rareList, uniqueList, visceraList } = useTemplateLists(props, activeDb, stacked);

  useDatabaseFindShortcut({
    activeDb,
    game,
    onSelectDb: setSelected,
    rareSearchRef,
    uniqueSearchRef,
  });

  return (
    <section aria-label="Item database" className="item-db">
      {!stacked && <DatabaseSelector game={game} activeDb={activeDb} onSelect={setSelected} />}
      {(stacked || activeDb === "Unique") && (
        <UniqueItemPicker
          key={`Unique-${game}`}
          game={game}
          noun="Unique"
          list={uniqueList}
          character={character}
          disabled={disabled}
          weaponSet={weaponSet}
          searchInputRef={uniqueSearchRef}
          onPick={onPick}
          onDirectEquip={onDirectEquip}
          onAddToPool={onAddToPool}
        />
      )}
      {(stacked || activeDb === "Rare") && (
        <UniqueItemPicker
          key={`Rare-${game}`}
          game={game}
          noun="Rare"
          list={rareList}
          character={character}
          disabled={disabled}
          weaponSet={weaponSet}
          searchInputRef={rareSearchRef}
          onPick={onPick}
          onDirectEquip={onDirectEquip}
          onAddToPool={onAddToPool}
        />
      )}
      {game === "poe1" && activeDb === "Viscera" && (
        <UniqueItemPicker
          key={`Viscera-${game}`}
          game={game}
          noun="Viscera"
          list={visceraList}
          character={character}
          disabled={disabled}
          weaponSet={weaponSet}
          searchInputRef={visceraSearchRef}
          onPick={onPick}
          onDirectEquip={onDirectEquip}
          onAddToPool={onAddToPool}
        />
      )}
    </section>
  );
}

export { UniqueBrowser };
