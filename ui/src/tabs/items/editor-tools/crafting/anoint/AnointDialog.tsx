// Inline handlers are idiomatic React; list bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// The anoint edit removes an anoint with null, as its IPC payload does.
/* oxlint-disable unicorn/no-null */

// Props carry readonly tree notable arrays and ranking entries.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AnointRankEntry, Game } from "../../../../../backend/types";
import { MAX_ANOINT_RESULTS, useAnointRanking } from "./use-anoint-ranking";
import { useMemo, useState } from "react";
import type { AnointOption } from "./tree-notables";
import { AnointRankControls } from "./AnointRankControls";
import type { AnointRanking } from "./anoint-rank-settings";
import { DEFAULT_ANOINT_RANK_SETTINGS } from "./anoint-rank-settings";
import type { JSX } from "react";
import { ManualAnointList } from "./ManualAnointList";
import { Modal } from "../../../../../header/modals/Modal";
import { RankedAnointList } from "./RankedAnointList";

const NO_RANKED_ENTRIES: readonly AnointRankEntry[] = [];

/** `PoE` 1 anoints use Blight oils; `PoE` 2 instills use Distilled Emotions. */
const SEARCH_PLACEHOLDERS: Readonly<Record<Game, string>> = {
  poe1: "Filter by name, stat, or oil…",
  poe2: "Filter by name, stat, or emotion…",
};

interface AnointDialogProps {
  readonly game: Game;
  /** The zero-based anoint that the dialog sets. */
  readonly slot: number;
  /** The notable of the anoint at `slot`, if any. */
  readonly current: string | undefined;
  readonly notables: readonly AnointOption[];
  readonly buildRevision: number;
  /** Impact ranking. `undefined` when the backend cannot rank this item. */
  readonly anointRanking?: AnointRanking | undefined;
  /** Sets the anoint at `slot` to the notable, or removes it with `null`. */
  readonly onApply: (slot: number, notable: string | null) => Promise<boolean>;
  readonly onClose: () => void;
}

function matchesManualQuery(node: AnointOption, needle: string): boolean {
  return (
    node.name.toLowerCase().includes(needle) ||
    node.stats.some((stat) => stat.toLowerCase().includes(needle)) ||
    (node.recipe?.some((oil) => oil.toLowerCase().includes(needle)) ?? false)
  );
}

function filterManualNotables(
  notables: readonly AnointOption[],
  query: string,
): readonly AnointOption[] {
  const needle = query.trim().toLowerCase();
  return notables.filter((node) => matchesManualQuery(node, needle)).slice(0, MAX_ANOINT_RESULTS);
}

/** The label of the apply button of upstream `ItemsTabClass:AnointDisplayItem`. */
function applyLabel(selected: string | undefined, current: string | undefined): string {
  if (selected !== undefined) {
    return `Anoint ${selected}`;
  }
  if (current !== undefined) {
    return `Remove ${current}`;
  }
  return "No Anoint";
}

/**
 * The "Anoint Item" dialog of upstream `ItemsTab`: a searchable list of the notables of the tree.
 * The apply button anoints the chosen notable, or removes the anoint when none is chosen.
 */
function AnointDialog({
  game,
  slot,
  current,
  notables,
  buildRevision,
  anointRanking,
  onApply,
  onClose,
}: AnointDialogProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<string>();
  const [applying, setApplying] = useState(false);
  const settings = anointRanking?.settings ?? DEFAULT_ANOINT_RANK_SETTINGS;
  const ranking = useAnointRanking(anointRanking?.rank, {
    anoint: slot,
    buildRevision,
    enabled: settings.enabled,
    query,
    stat: settings.stat,
  });
  const matches = useMemo(() => filterManualNotables(notables, query), [notables, query]);
  const rankedEntries = ranking.result?.entries ?? NO_RANKED_ENTRIES;

  async function apply(): Promise<void> {
    if (selected === undefined && current === undefined) {
      onClose();
      return;
    }
    setApplying(true);
    const ok = await onApply(slot, selected ?? null);
    setApplying(false);
    if (ok) {
      onClose();
    }
  }

  return (
    <Modal title="Anoint Item" onClose={onClose} closeButton={false}>
      <div className="anoint-dialog">
        {anointRanking !== undefined && (
          <AnointRankControls
            settings={settings}
            disabled={applying}
            ranking={ranking}
            onChange={(next) => {
              anointRanking.onSettingsChange(next);
            }}
          />
        )}
        <input
          type="search"
          aria-label="Search anoint notable"
          placeholder={SEARCH_PLACEHOLDERS[game]}
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
          }}
        />
        {notables.length === 0 && anointRanking === undefined && (
          <p className="muted item-control-hint">Load game data to search passive tree notables.</p>
        )}
        {settings.enabled && (
          <RankedAnointList
            entries={rankedEntries}
            selected={selected}
            disabled={applying}
            onSelect={setSelected}
          />
        )}
        {!settings.enabled && (
          <ManualAnointList
            matches={matches}
            selected={selected}
            disabled={applying}
            onSelect={setSelected}
          />
        )}
        <div className="modal-actions">
          <button
            type="button"
            disabled={applying}
            onClick={() => {
              void apply();
            }}
          >
            {applyLabel(selected, current)}
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </div>
    </Modal>
  );
}

export { AnointDialog };
