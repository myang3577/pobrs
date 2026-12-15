// Tabs of the workspace and their buttons in the sidebar.

import type { Tab } from "../workspace/Workspace";

/** Rows of tab buttons at the top of the sidebar, in the order of upstream `Build.lua`. */
const TAB_ROWS: readonly (readonly Tab[])[] = [
  ["Import", "Notes", "Config"],
  ["Tree", "Skills", "Items", "Calcs"],
  ["Party", "Compare", "Preview"],
];

const TAB_LABELS: Readonly<Record<Tab, string>> = {
  Calcs: "Calcs",
  Compare: "Compare",
  Config: "Configuration",
  Import: "Import/Export Build",
  Items: "Items",
  Notes: "Notes",
  Party: "Party",
  Preview: "Preview",
  Skills: "Skills",
  Tree: "Tree",
};

export { TAB_LABELS, TAB_ROWS };
