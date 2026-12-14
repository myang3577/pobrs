import type { SavedTimelessFinder, TimelessModFilter } from "../../../../backend/types";
import { useRef, useState } from "react";
import { savedWith } from "./saved-finder";
import { searchListText } from "./search-list";

/** The saved state of the finder (`<TimelessData>`), and the save of a change by the user. */
interface SavedFinder {
  readonly saved: SavedTimelessFinder;
  readonly onSave: (state: SavedTimelessFinder) => void;
}

/** The two search lists: `Desired Nodes` (`searchList`) and `Fallback Nodes`. */
type SearchList = "desired" | "fallback";

/** The saved field of each list. */
const LIST_FIELDS = {
  desired: "search_list",
  fallback: "search_list_fallback",
} as const satisfies Record<SearchList, keyof SavedTimelessFinder>;

interface SavedLists {
  /** The current saved state. */
  readonly state: SavedTimelessFinder;
  /** Saves the state that `change` makes of the current state. */
  readonly save: (change: (state: SavedTimelessFinder) => SavedTimelessFinder) => void;
  /** Saves `fields` of the state. */
  readonly saveFields: (fields: Partial<SavedTimelessFinder>) => void;
  /** The text of each list. */
  readonly lists: Readonly<Record<SearchList, string>>;
  readonly setList: (list: SearchList, text: string) => void;
  /** Replaces the fallback list with generated weights, if the jewel type is still the same. */
  readonly handleGenerated: (jewelType: number, weights: readonly TimelessModFilter[]) => void;
}

/**
 * The saved state of the finder and its search lists. Like upstream, the lists are text that the
 * user can edit, and each change saves.
 */
function useSavedFinder({ onSave, saved }: SavedFinder, jewelType: number): SavedLists {
  const [state, setState] = useState(saved);
  // A generated list arrives later; it must not undo the changes that the user made meanwhile.
  const latest = useRef(saved);
  function save(change: (state: SavedTimelessFinder) => SavedTimelessFinder): void {
    const next = change(latest.current);
    latest.current = next;
    setState(next);
    onSave(next);
  }
  function saveFields(fields: Partial<SavedTimelessFinder>): void {
    save((current) => savedWith(current, fields, jewelType));
  }
  return {
    handleGenerated: (type, weights) => {
      // The jewel type can change while the weights generate.
      if (type === (latest.current.jewel_type ?? jewelType)) {
        saveFields({ search_list_fallback: searchListText(weights) });
      }
    },
    lists: { desired: state.search_list ?? "", fallback: state.search_list_fallback ?? "" },
    save,
    saveFields,
    setList: (list, text) => {
      saveFields({ [LIST_FIELDS[list]]: text });
    },
    state,
  };
}

export { useSavedFinder };
export type { SavedFinder, SavedLists, SearchList };
