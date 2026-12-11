// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, RareItemOption, UniqueItemOption } from "../../../backend/types";
import { useCallback, useState } from "react";
import type { CharacterLimits } from "./unique-filters";
import type { JSX } from "react";
import { UniqueItemPicker } from "./UniqueItemPicker";
import type { UniquePickerActions } from "./UniqueItemPicker";
import { useGameList } from "../../use-game-list";

interface UniqueBrowserProps extends UniquePickerActions {
  readonly game: Game;
  readonly loaded: boolean;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  readonly listRares: (game: Game) => Promise<readonly RareItemOption[]>;
  readonly character: CharacterLimits;
  readonly disabled: boolean;
}

type Database = "Rare" | "Unique";

const DATABASES: readonly (readonly [Database, string])[] = [
  ["Unique", "Browse Uniques"],
  ["Rare", "Browse Rare Templates"],
];

/** A rare template has no league, source, or requirements to filter by. */
function listedRare(rare: RareItemOption): UniqueItemOption {
  return {
    ...rare,
    base_lines: [],
    // oxlint-disable unicorn/no-null -- The fields of a unique without a league or source.
    league: null,
    req_dex: 0,
    req_int: 0,
    req_level: 0,
    req_str: 0,
    source: null,
    // oxlint-enable unicorn/no-null
  };
}

function toggled(current: Database | undefined, database: Database): Database | undefined {
  if (current === database) {
    return undefined;
  }
  return database;
}

/** Toggle buttons and the item database. The items load when a database opens. */
function UniqueBrowser({
  game,
  loaded,
  listUniques,
  listRares,
  character,
  disabled,
  onPick,
  onDirectEquip,
  onAddToPool,
}: UniqueBrowserProps): JSX.Element {
  const [open, setOpen] = useState<Database>();
  const listDatabase = useCallback(
    async (listedGame: Game) => {
      if (open === "Rare") {
        const rares = await listRares(listedGame);
        return rares.map((rare) => listedRare(rare));
      }
      return listUniques(listedGame);
    },
    [listRares, listUniques, open],
  );
  const list = useGameList(listDatabase, game, { enabled: open !== undefined, loaded });
  return (
    <>
      <div className="form-row">
        {DATABASES.map(([database, label]) => (
          <button
            key={database}
            type="button"
            aria-expanded={open === database}
            disabled={disabled}
            onClick={() => {
              setOpen((current) => toggled(current, database));
            }}
          >
            {label}
          </button>
        ))}
      </div>
      {open !== undefined && (
        <UniqueItemPicker
          key={open}
          game={game}
          noun={open}
          list={list}
          character={character}
          onPick={onPick}
          onDirectEquip={onDirectEquip}
          onAddToPool={onAddToPool}
        />
      )}
    </>
  );
}

export { UniqueBrowser };
