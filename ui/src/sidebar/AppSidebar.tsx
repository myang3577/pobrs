// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { AboutFooter } from "../header/AboutFooter";
import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { Sidebar } from "./Sidebar";
import { SidebarNav } from "./SidebarNav";
import { SidebarWarnings } from "./SidebarWarnings";
import type { Tab } from "../workspace/Workspace";
import type { Workbench } from "../state/use-workbench";

interface AppSidebarProps {
  readonly tab: Tab;
  readonly onSelectTab: (tab: Tab) => void;
  /** The build of the active game. */
  readonly build: BuildView | undefined;
  readonly workbench: Workbench;
}

const NO_WARNINGS: readonly string[] = [];

/**
 * The left panel of upstream `Build.lua`: tab buttons and main skill above the scrolling build
 * stats, and the warnings under them.
 */
function AppSidebar({ tab, onSelectTab, build, workbench }: AppSidebarProps): JSX.Element {
  return (
    <div className="app-sidebar">
      <SidebarNav
        tab={tab}
        onSelectTab={onSelectTab}
        build={build}
        onSetMainSocketGroup={(group) => {
          void workbench.edits.handleSetMainSocketGroup(group);
        }}
        edits={workbench.edits}
        listMonsters={workbench.listMonsters}
        loadGemStates={workbench.getSkillGroupGemStates}
        buildRevision={workbench.buildRevision}
      />
      <Sidebar
        game={workbench.status?.active_game ?? "poe1"}
        build={build}
        getSidebarBreakdown={workbench.getSidebarBreakdown}
        buildRevision={workbench.buildRevision}
      />
      <SidebarWarnings warnings={build?.sidebar.warnings ?? NO_WARNINGS} />
      <AboutFooter appVersion={workbench.status?.app_version} />
    </div>
  );
}

export { AppSidebar };
