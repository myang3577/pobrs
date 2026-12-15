import type { FinderSelection } from "./options/use-timeless-options";
import type { NodeWeightControls } from "./weights/use-node-weights";
import type { SearchActions } from "./results/use-timeless-search";
import type { SearchList } from "./saved/use-saved-finder";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import type { TimelessModOption } from "../../../backend/types";
import { useNodeWeights } from "./weights/use-node-weights";
import { useState } from "react";
import { useTimelessOptions } from "./options/use-timeless-options";
import { useTimelessSearch } from "./results/use-timeless-search";

const NO_MODS: readonly TimelessModOption[] = [];

/** The state of the finder: its options and lists, the search, and the weight sliders. */
interface Finder {
  readonly selection: FinderSelection;
  readonly operation: SearchActions;
  readonly weights: NodeWeightControls;
  /** The searchable passives of the jewel type. */
  readonly mods: readonly TimelessModOption[];
  /** The list under the `Desired Nodes` and `Fallback Nodes` buttons. */
  readonly shown: SearchList;
  readonly handleShow: (list: SearchList) => void;
  /** Generates the fallback weights of a power stat. */
  readonly loadWeights: TimelessFinderActions["timelessFallbackWeights"];
}

function useFinder(actions: TimelessFinderActions): Finder {
  const selection = useTimelessOptions(actions.timelessFinderCatalog, actions);
  const operation = useTimelessSearch(actions);
  const [shown, setShown] = useState<SearchList>("desired");
  const mods = selection.catalog?.searchable_mods ?? NO_MODS;
  const { lists } = selection;
  const weights = useNodeWeights(mods, selection.options.jewelType, {
    onText: (text) => {
      lists.setList(shown, text);
    },
    text: lists.lists[shown],
  });
  return {
    handleShow: setShown,
    loadWeights: actions.timelessFallbackWeights,
    mods,
    operation,
    selection,
    shown,
    weights,
  };
}

export { useFinder };
export type { Finder };
