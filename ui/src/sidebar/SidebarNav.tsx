// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { TAB_LABELS, TAB_ROWS } from "../shared/workspace-tabs";
import type { BaselineComparison } from "../state/use-baseline-comparison";
import { BaselineControls } from "../header/baseline/BaselineControls";
import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { MainSkillSelect } from "./MainSkillSelect";
import type { SavedBuilds } from "../state/saved-builds/use-saved-builds";
import type { Tab } from "../Workspace";

interface SidebarNavProps {
  readonly tab: Tab;
  readonly onSelectTab: (tab: Tab) => void;
  /** The build of the active game. */
  readonly build: BuildView | undefined;
  readonly onSetMainSocketGroup: (mainSocketGroup: number) => void;
  readonly comparison: BaselineComparison;
  readonly savedBuilds: SavedBuilds;
}

/**
 * The tab buttons, the main skill, and the build comparison at the top of the sidebar, like the
 * left panel of upstream `Build.lua`.
 */
function SidebarNav({
  tab,
  onSelectTab,
  build,
  onSetMainSocketGroup,
  comparison,
  savedBuilds,
}: SidebarNavProps): JSX.Element {
  return (
    <nav className="sidebar-nav" aria-label="Build navigation">
      <div role="tablist" aria-label="Workspace tabs" className="sidebar-tabs">
        {TAB_ROWS.map((row) => (
          <div key={row.join(",")} className="sidebar-tab-row">
            {row.map((name) => (
              <button
                key={name}
                type="button"
                role="tab"
                aria-selected={tab === name}
                onClick={() => {
                  onSelectTab(name);
                }}
              >
                {TAB_LABELS[name]}
              </button>
            ))}
          </div>
        ))}
      </div>
      {build !== undefined && (
        <>
          <MainSkillSelect build={build} onSelect={onSetMainSocketGroup} />
          <div className="sidebar-compare">
            <BaselineControls build={build} comparison={comparison} savedBuilds={savedBuilds} />
          </div>
        </>
      )}
    </nav>
  );
}

export { SidebarNav };
