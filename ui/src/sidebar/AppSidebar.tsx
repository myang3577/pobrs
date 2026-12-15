// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { AboutFooter } from "../header/AboutFooter";
import type { BaselineComparison } from "../state/use-baseline-comparison";
import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { Sidebar } from "./Sidebar";
import { SidebarNav } from "./SidebarNav";
import type { Tab } from "../workspace/Workspace";
import type { Workbench } from "../state/use-workbench";

interface AppSidebarProps {
  readonly tab: Tab;
  readonly onSelectTab: (tab: Tab) => void;
  /** The build of the active game. */
  readonly build: BuildView | undefined;
  readonly workbench: Workbench;
  readonly comparison: BaselineComparison;
  readonly onInspectStat: (stat: string) => void;
  /** Stat whose breakdown is open. */
  readonly inspectedStat: string | undefined;
}

/** The left panel: tab buttons, main skill, and comparison above the scrolling build stats. */
function AppSidebar({
  tab,
  onSelectTab,
  build,
  workbench,
  comparison,
  onInspectStat,
  inspectedStat,
}: AppSidebarProps): JSX.Element {
  return (
    <div className="app-sidebar">
      <SidebarNav
        tab={tab}
        onSelectTab={onSelectTab}
        build={build}
        onSetMainSocketGroup={(group) => {
          void workbench.edits.handleSetMainSocketGroup(group);
        }}
        comparison={comparison}
        savedBuilds={workbench.savedBuilds}
        edits={workbench.edits}
        listMonsters={workbench.listMonsters}
      />
      <Sidebar
        game={workbench.status?.active_game ?? "poe1"}
        build={build}
        baseline={comparison.baseline?.stats}
        toggles={workbench.edits}
        onInspectStat={onInspectStat}
        inspectedStat={inspectedStat}
        getStatBreakdown={workbench.getStatBreakdown}
        buildRevision={workbench.buildRevision}
      />
      <AboutFooter appVersion={workbench.status?.app_version} />
    </div>
  );
}

export { AppSidebar };
