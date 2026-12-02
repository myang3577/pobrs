// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView } from "./backend/types";
import { CalcsTab } from "./tabs/CalcsTab";
import { ConfigTab } from "./tabs/ConfigTab";
import { ImportTab } from "./tabs/ImportTab";
import { ItemsTab } from "./tabs/ItemsTab";
import type { JSX } from "react";
import { NotesTab } from "./tabs/NotesTab";
import { SkillsTab } from "./tabs/SkillsTab";
import { TreeTab } from "./tree/TreeTab";
import type { Workbench } from "./use-workbench";

const TABS = ["Import", "Tree", "Skills", "Items", "Calcs", "Config", "Notes"] as const;
type Tab = (typeof TABS)[number];

interface WorkspaceProps {
  readonly tab: Tab;
  /** The build of the active game. */
  readonly build: BuildView | undefined;
  readonly workbench: Workbench;
}

const PANELS: Readonly<Record<Tab, (props: WorkspaceProps) => JSX.Element>> = {
  Calcs: ({ build }) => <CalcsTab build={build} />,
  Config: ({ build }) => <ConfigTab build={build} />,
  Import: ({ build, workbench }) => (
    <ImportTab
      status={workbench.status}
      build={build}
      error={workbench.error}
      notice={workbench.notice}
      onImport={workbench.handleImport}
      onLoadData={workbench.handleLoadData}
    />
  ),
  Items: ({ build }) => <ItemsTab build={build} />,
  Notes: ({ build }) => <NotesTab build={build} />,
  Skills: ({ build }) => <SkillsTab build={build} />,
  Tree: ({ build, workbench }) => (
    <TreeTab tree={workbench.tree} allocated={build?.allocated_nodes ?? []} />
  ),
};

/** The panel of the selected tab. */
function Workspace(props: WorkspaceProps): JSX.Element {
  return PANELS[props.tab](props);
}

export { TABS, Workspace };
export type { Tab };
