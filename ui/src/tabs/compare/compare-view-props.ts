// The props and persistent sub-view state of each view of the Compare tab.

import type {
  BuildDiff,
  BuildView,
  CalcsSkillTarget,
  ComparePowerCategories,
  ComparedEdit,
} from "../../backend/types";
import type { CalcsOptionValues } from "../calcs/sections/calcs-options";
import type { PowerColumn } from "./summary/power-rows";
import type { Workbench } from "../../state/use-workbench";
import { useState } from "react";

const ALL_POWER_CATEGORIES: ComparePowerCategories = {
  config: true,
  items: true,
  skill_gems: true,
  support_gems: true,
  tree: true,
};

interface ComparePowerState {
  readonly stat: string;
  readonly setStat: (stat: string) => void;
  readonly categories: ComparePowerCategories;
  readonly setCategories: (categories: ComparePowerCategories) => void;
  readonly sortColumn: PowerColumn;
  readonly setSortColumn: (column: PowerColumn) => void;
}

/**
 * The Calcs view choices of each build. An `undefined` option or target starts from what the build
 * saved for its Calcs tab, as upstream shows the Calcs inputs of each build.
 */
interface CompareCalcsViewState {
  readonly onlyDifferences: boolean;
  readonly setOnlyDifferences: (only: boolean) => void;
  readonly primaryOptions: CalcsOptionValues | undefined;
  readonly setPrimaryOptions: (options: CalcsOptionValues) => void;
  readonly comparedOptions: CalcsOptionValues | undefined;
  readonly setComparedOptions: (options: CalcsOptionValues) => void;
  readonly primaryTarget: CalcsSkillTarget | undefined;
  readonly setPrimaryTarget: (target: CalcsSkillTarget | undefined) => void;
  readonly comparedTarget: CalcsSkillTarget | undefined;
  readonly setComparedTarget: (target: CalcsSkillTarget | undefined) => void;
}

interface CompareConfigViewState {
  readonly query: string;
  readonly setQuery: (query: string) => void;
  readonly showAll: boolean;
  readonly setShowAll: (showAll: boolean) => void;
}

interface CompareViewState {
  readonly power: ComparePowerState;
  readonly treeOverlay: boolean;
  readonly setTreeOverlay: (overlay: boolean) => void;
  readonly itemsExpanded: boolean;
  readonly setItemsExpanded: (expanded: boolean) => void;
  readonly calcs: CompareCalcsViewState;
  readonly config: CompareConfigViewState;
}

function usePowerViewState(): ComparePowerState {
  const [stat, setStat] = useState("");
  const [categories, setCategories] = useState<ComparePowerCategories>(ALL_POWER_CATEGORIES);
  const [sortColumn, setSortColumn] = useState<PowerColumn>("impact");
  return { categories, setCategories, setSortColumn, setStat, sortColumn, stat };
}

function useCalcsViewState(): CompareCalcsViewState {
  const [onlyDifferences, setOnlyDifferences] = useState(true);
  const [primaryOptions, setPrimaryOptions] = useState<CalcsOptionValues>();
  const [comparedOptions, setComparedOptions] = useState<CalcsOptionValues>();
  const [primaryTarget, setPrimaryTarget] = useState<CalcsSkillTarget>();
  const [comparedTarget, setComparedTarget] = useState<CalcsSkillTarget>();
  return {
    comparedOptions,
    comparedTarget,
    onlyDifferences,
    primaryOptions,
    primaryTarget,
    setComparedOptions,
    setComparedTarget,
    setOnlyDifferences,
    setPrimaryOptions,
    setPrimaryTarget,
  };
}

function useConfigViewState(): CompareConfigViewState {
  const [query, setQuery] = useState("");
  const [showAll, setShowAll] = useState(false);
  return { query, setQuery, setShowAll, showAll };
}

/** Holds sub-view UI state in `CompareTab` so switching sub-tabs does not reset it. */
function useCompareViewState(): CompareViewState {
  const power = usePowerViewState();
  const [treeOverlay, setTreeOverlay] = useState(true);
  const [itemsExpanded, setItemsExpanded] = useState(false);
  const calcs = useCalcsViewState();
  const config = useConfigViewState();
  return { calcs, config, itemsExpanded, power, setItemsExpanded, setTreeOverlay, treeOverlay };
}

/** What each view of the Compare tab shows and changes. */
interface CompareViewProps {
  /** The active build, the left side. */
  readonly primary: BuildView;
  /** The shown compared build, the right side. */
  readonly compared: BuildView;
  /** What the compared build changes relative to the active build, without stats. */
  readonly diff: BuildDiff;
  /** 0-based position of the compared build. */
  readonly index: number;
  /** Name of the active build. */
  readonly primaryLabel: string;
  /** Name of the compared build. */
  readonly comparedLabel: string;
  /** The queries and the edits of the active build. */
  readonly workbench: Workbench;
  /** Edits the compared build. */
  readonly onEditCompared: (edit: ComparedEdit) => Promise<boolean>;
  /** Persistent UI state shared across sub-views while the Compare tab stays mounted. */
  readonly viewState: CompareViewState;
}

export { useCompareViewState };
export type { CompareViewProps, CompareViewState };
