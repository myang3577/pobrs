import type { SavedTimelessFinder, TimelessModOption } from "../../../../backend/types";
import {
  hiddenDesiredIds,
  hiddenLines,
  searchListFilters,
  searchListText,
  validFilter,
} from "./search-list";
import { useRef, useState } from "react";
import type { FinderFilter } from "./search-list";
import { savedWith } from "./saved-finder";

/** Generated or edited fallback weights and the jewel type that they belong to. */
interface FallbackList {
  readonly jewelType: number;
  readonly filters: readonly FinderFilter[];
}

/** The saved state of the finder (`<TimelessData>`), and the save of a change by the user. */
interface SavedFinder {
  readonly saved: SavedTimelessFinder;
  readonly onSave: (state: SavedTimelessFinder) => void;
}

interface SavedLists {
  /** The current saved state. */
  readonly state: SavedTimelessFinder;
  /** Saves the state that `change` makes of the current state. */
  readonly save: (change: (state: SavedTimelessFinder) => SavedTimelessFinder) => void;
  /** Saves `fields` of the state. */
  readonly saveFields: (fields: Partial<SavedTimelessFinder>) => void;
  /** The `Desired Nodes` rows (`searchList`). */
  readonly filters: readonly FinderFilter[];
  readonly hiddenDesiredIds: readonly string[];
  /** The `Fallback Nodes` rows of the jewel type (`searchListFallback`). */
  readonly fallback: readonly FinderFilter[];
  readonly setFilters: (filters: readonly FinderFilter[]) => void;
  readonly setFallback: (jewelType: number, fallback: readonly FinderFilter[]) => void;
  /** Shows the rows of the saved lists again, after a change of the jewel type clears them. */
  readonly resetRows: () => void;
}

/**
 * The saved state of the finder and its search lists. The rows come from the saved lists until
 * the user changes them, as upstream's finder reads `searchList` and `searchListFallback` when it
 * opens. A change with valid weights writes the list again.
 */
function useSavedFinder(
  { onSave, saved }: SavedFinder,
  jewelType: number,
  mods: readonly TimelessModOption[],
): SavedLists {
  const [state, setState] = useState(saved);
  // A generated list arrives later; it must not undo the changes that the user made meanwhile.
  const latest = useRef(saved);
  const [edited, setEdited] = useState<readonly FinderFilter[]>();
  const [generated, setGenerated] = useState<FallbackList>();
  function rows(text: string | undefined): readonly FinderFilter[] {
    return searchListFilters(text ?? "", mods, jewelType);
  }
  function save(change: (state: SavedTimelessFinder) => SavedTimelessFinder): void {
    const next = change(latest.current);
    latest.current = next;
    setState(next);
    onSave(next);
  }
  function saveFields(fields: Partial<SavedTimelessFinder>): void {
    save((current) => savedWith(current, fields, jewelType));
  }
  function fallbackRows(): readonly FinderFilter[] {
    if (generated?.jewelType === jewelType) {
      return generated.filters;
    }
    return rows(state.search_list_fallback);
  }
  return {
    fallback: fallbackRows(),
    filters: edited ?? rows(state.search_list),
    hiddenDesiredIds: hiddenDesiredIds(state.search_list ?? "", mods),
    resetRows: () => {
      setEdited(undefined);
      setGenerated(undefined);
    },
    save,
    saveFields,
    setFallback: (type, filters) => {
      setGenerated({ filters, jewelType: type });
      // The jewel type can change while the weights generate.
      const currentType = latest.current.jewel_type ?? jewelType;
      if (type === currentType && filters.every((filter) => validFilter(filter))) {
        const hidden = hiddenLines(latest.current.search_list_fallback ?? "", mods);
        saveFields({ search_list_fallback: searchListText(filters, hidden) });
      }
    },
    setFilters: (filters) => {
      setEdited(filters);
      if (filters.every((filter) => validFilter(filter))) {
        const hidden = hiddenLines(latest.current.search_list ?? "", mods);
        saveFields({ search_list: searchListText(filters, hidden) });
      }
    },
    state,
  };
}

export { useSavedFinder };
export type { SavedFinder, SavedLists };
