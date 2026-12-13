// The views of the Compare tab, in the order of upstream's sub-tab buttons.

import { CompareCalcs } from "./calcs/CompareCalcs";
import { CompareConfig } from "./config/CompareConfig";
import { CompareItems } from "./items/CompareItems";
import { CompareSkills } from "./skills/CompareSkills";
import { CompareSummary } from "./summary/CompareSummary";
import { CompareTree } from "./tree/CompareTree";

const COMPARE_VIEWS = {
  Calcs: CompareCalcs,
  Config: CompareConfig,
  Items: CompareItems,
  Skills: CompareSkills,
  Summary: CompareSummary,
  Tree: CompareTree,
} as const;

type CompareViewName = keyof typeof COMPARE_VIEWS;

const VIEW_ORDER: readonly CompareViewName[] = [
  "Summary",
  "Tree",
  "Skills",
  "Items",
  "Calcs",
  "Config",
];

export { COMPARE_VIEWS, VIEW_ORDER };
export type { CompareViewName };
