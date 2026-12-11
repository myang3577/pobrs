// Tabs of the workspace and their buttons in the sidebar.

import type { Tab } from "../Workspace";

/** Rows of tab buttons at the top of the sidebar, in the order of upstream `Build.lua`. */
const TAB_ROWS: readonly (readonly Tab[])[] = [
  ["Import", "Notes", "Config"],
  ["Tree", "Skills", "Items", "Calcs"],
];

const TAB_LABELS: Readonly<Record<Tab, string>> = {
  Calcs: "Calcs",
  Config: "Config",
  Import: "Import/Export",
  Items: "Items",
  Notes: "Notes",
  Skills: "Skills",
  Tree: "Tree",
};

export { TAB_LABELS, TAB_ROWS };
