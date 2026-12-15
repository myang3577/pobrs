// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildView, IpcClient } from "../backend/types";
import { TAB_LABELS, TAB_ROWS } from "../shared/workspace-tabs";
import type { BuildEdits } from "../state/edits/use-build-edits";
import type { JSX } from "react";
import type { LoadGemStates } from "../tabs/skills/group-header/SkillGroupTooltip";
import { MainSkillChoices } from "../shared/skill-choices/MainSkillChoices";
import { MainSkillSelect } from "./MainSkillSelect";
import type { Tab } from "../workspace/Workspace";

interface SidebarNavProps {
  readonly tab: Tab;
  readonly onSelectTab: (tab: Tab) => void;
  /** The build of the active game. */
  readonly build: BuildView | undefined;
  readonly onSetMainSocketGroup: (mainSocketGroup: number) => void;
  readonly edits: BuildEdits;
  readonly listMonsters: IpcClient["listMonsters"];
  readonly loadGemStates: LoadGemStates;
  readonly buildRevision: number;
}

/** The tab buttons and the main skill at the top of the sidebar, like upstream `Build.lua`. */
function SidebarNav({
  tab,
  onSelectTab,
  build,
  onSetMainSocketGroup,
  edits,
  listMonsters,
  loadGemStates,
  buildRevision,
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
          <MainSkillSelect
            build={build}
            onSelect={onSetMainSocketGroup}
            loadGemStates={loadGemStates}
            buildRevision={buildRevision}
          />
          <MainSkillChoices build={build} edits={edits} listMonsters={listMonsters} />
        </>
      )}
    </nav>
  );
}

export { SidebarNav };
