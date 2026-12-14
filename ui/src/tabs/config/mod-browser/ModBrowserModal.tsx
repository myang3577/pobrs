// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// DOM events and refs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, IpcClient, ModBrowserEntry } from "../../../backend/types";
import type { JSX, KeyboardEvent, RefObject } from "react";
import { gameListNotice, noticeRole, useGameList } from "../../use-game-list";
import { useMemo, useRef, useState } from "react";
import { ModBrowserControls } from "./ModBrowserControls";
import { ModBrowserList } from "./ModBrowserList";
import { Modal } from "../../../header/modals/Modal";
import { filterBrowserMods } from "./mod-search";

interface ModBrowserModalProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly listModBrowserEntries: IpcClient["listModBrowserEntries"];
  readonly onAdd: (modText: string) => void;
  readonly onClose: () => void;
}

function nextSelectionIndex(key: string, current: number, count: number): number | undefined {
  if (count === 0) {
    return undefined;
  }
  if (key === "ArrowDown") {
    return Math.min(count - 1, current + 1);
  }
  if (key === "ArrowUp") {
    return Math.max(0, current - 1);
  }
  return undefined;
}

function useModBrowserList(
  entries: readonly ModBrowserEntry[],
  listRef: RefObject<HTMLDivElement | null>,
): {
  readonly query: string;
  readonly filtered: readonly ModBrowserEntry[];
  readonly selectedIndex: number;
  readonly selected: ModBrowserEntry | undefined;
  readonly handleSelect: (index: number) => void;
  readonly handleQueryChange: (next: string) => void;
  readonly handleKeyDown: (event: KeyboardEvent<HTMLInputElement>) => void;
} {
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const filtered = useMemo(() => filterBrowserMods(entries, query), [entries, query]);
  const selected = filtered[selectedIndex] ?? filtered[0];

  function handleQueryChange(next: string): void {
    setQuery(next);
    setSelectedIndex(0);
    if (listRef.current !== null) {
      listRef.current.scrollTop = 0;
    }
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>): void {
    const next = nextSelectionIndex(event.key, selectedIndex, filtered.length);
    if (next !== undefined) {
      event.preventDefault();
      setSelectedIndex(next);
    }
  }

  return {
    filtered,
    handleKeyDown,
    handleQueryChange,
    handleSelect: setSelectedIndex,
    query,
    selected,
    selectedIndex,
  };
}

/** Upstream Mod Browser popup (`Modules/ConfigModBrowser.lua`) for picking a supported mod line. */
function ModBrowserModal({
  game,
  loaded,
  listModBrowserEntries,
  onAdd,
  onClose,
}: ModBrowserModalProps): JSX.Element {
  const entries = useGameList(listModBrowserEntries, game, { enabled: true, loaded });
  const searchRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const list = useModBrowserList(entries.items, listRef);
  const notice = gameListNotice(entries, "modifiers");

  function handleActivate(entry: ModBrowserEntry): void {
    onAdd(entry.text);
    onClose();
  }

  return (
    <Modal title="Mod Browser" onClose={onClose} closeButton={false}>
      {notice !== undefined && (
        <p className="muted" role={noticeRole(entries)}>
          {notice}
        </p>
      )}
      {notice === undefined && (
        <ModBrowserList
          items={list.filtered}
          selectedIndex={list.selectedIndex}
          listRef={listRef}
          onSelect={list.handleSelect}
          onActivate={handleActivate}
        />
      )}
      <ModBrowserControls
        query={list.query}
        canAdd={list.selected !== undefined}
        searchRef={searchRef}
        onQueryChange={list.handleQueryChange}
        onKeyDown={list.handleKeyDown}
        onSubmit={(event) => {
          event.preventDefault();
          if (list.selected !== undefined) {
            handleActivate(list.selected);
          }
        }}
        onCancel={() => {
          onClose();
        }}
      />
    </Modal>
  );
}

export { ModBrowserModal };
