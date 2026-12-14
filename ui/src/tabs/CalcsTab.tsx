// Inline handlers and IPC props are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type {
  BuildView,
  IpcClient,
  MonsterLibrary,
  TreeGraphView,
  ViewStateChange,
} from "../backend/types";
import { CalcSections } from "./calcs/sections/CalcSections";
import { CalcsLibraryModal } from "./calcs/CalcsLibraryModal";
import { CalcsSearch } from "./calcs/sections/CalcsSearch";
import { CellBreakdownPanel } from "./calcs/sections/breakdown/CellBreakdownPanel";
import type { JSX } from "react";
import { StatBreakdownPanel } from "./calcs/StatBreakdownPanel";
import { ViewSkillDetailsCard } from "./calcs/inspect/ViewSkillDetailsCard";
import type { ViewSkillDetailsCardProps } from "./calcs/inspect/ViewSkillDetailsCard";
import { useCalcsTab } from "./calcs/use-calcs-tab";
import { useState } from "react";

/**
 * Upstream Calcs tab: top-left Search edit, 3-column `View Skill Details` section, multi-column
 * calculation sections with collapse & pop-out overlays, and cell-anchored breakdowns.
 */
interface CalcsTabProps {
  readonly build: BuildView | undefined;
  /** Passive tree graph for passive-node previews in breakdown tables. */
  readonly tree?: TreeGraphView | undefined;
  /** Monotonic revision counter that refreshes any open stat breakdown after edits. */
  readonly buildRevision: number;
  /** Backend query for opt-in modifier breakdowns. */
  readonly getStatBreakdown: IpcClient["getStatBreakdown"];
  /** Backend query that calculates the build for the tab. */
  readonly inspectCalcs: IpcClient["inspectCalcs"];
  /** Loads gem states for the Socket Group hover tooltip. */
  readonly loadGemStates?: ViewSkillDetailsCardProps["loadGemStates"];
  /** Lists monsters for the Spectre / Beast library modal. */
  readonly listMonsters?: IpcClient["listMonsters"] | undefined;
  /** Saves chosen Spectres / Beasts into the build. */
  readonly onSetMonsterLibrary?:
    | ((library: MonsterLibrary, ids: readonly string[]) => Promise<string | undefined>)
    | undefined;
  /** Changes the choices of the Calcs tab about a skill. */
  readonly onUpdateChoices: ViewSkillDetailsCardProps["onUpdateChoices"];
  /** Stat whose breakdown is open (from sidebar). */
  readonly selectedStat: string | undefined;
  /** Increments when external navigation (e.g. Sidebar) resets Calcs mode & target. */
  readonly targetResetCount?: number | undefined;
  /** Selects a stat. Without a stat, it closes the breakdown. */
  readonly onSelectedStatChange: (stat?: string) => void;
  /** Keeps the skill, the options, and the collapsed sub-sections in the build for a save. */
  readonly onSetViewState?: ((change: ViewStateChange) => unknown) | undefined;
}

const NO_STRINGS: Readonly<Record<string, string>> = {};

function libraryOpener(
  listMonsters: CalcsTabProps["listMonsters"],
  onSetMonsterLibrary: CalcsTabProps["onSetMonsterLibrary"],
  setOpenLibrary: (library: MonsterLibrary) => void,
): ((library: MonsterLibrary) => void) | undefined {
  if (listMonsters !== undefined && onSetMonsterLibrary !== undefined) {
    return setOpenLibrary;
  }
  return undefined;
}

function CalcsTab(props: CalcsTabProps): JSX.Element {
  const {
    build,
    tree,
    buildRevision,
    loadGemStates,
    listMonsters,
    onSetMonsterLibrary,
    onUpdateChoices,
  } = props;
  const tab = useCalcsTab(props);
  const { closeBreakdown, selection, state } = tab.breakdown;
  const [search, setSearch] = useState("");
  const [openLibrary, setOpenLibrary] = useState<MonsterLibrary>();
  const handleOpenLibrary = libraryOpener(listMonsters, onSetMonsterLibrary, setOpenLibrary);

  return (
    <section aria-label="Calcs" className="tab-panel calcs-tab-panel">
      {selection.selectedStat !== undefined && (
        <StatBreakdownPanel
          statKey={selection.selectedStat}
          status={state.status}
          breakdown={state.breakdown}
          error={state.error}
          onClose={closeBreakdown}
        />
      )}
      <div className="calcs-scroll-area">
        <CalcsSearch value={search} onChange={setSearch} />
        <CalcSections
          sections={tab.inspected.sections}
          skillDetailsCollapsed={tab.skillSelectCollapsed}
          poppedOutIds={tab.poppedOutIds}
          search={search}
          selection={tab.cells}
          onCollapse={tab.handleCollapse}
          onPopOut={tab.handlePopOut}
        >
          {build?.evaluated === true && (
            <ViewSkillDetailsCard
              build={build}
              buildRevision={buildRevision}
              groupIndex={tab.groupIndex}
              choices={tab.inspected.build?.skill_choices}
              options={tab.options}
              hasMinion={tab.inspected.hasMinion}
              strings={tab.inspected.build?.strings ?? NO_STRINGS}
              search={search}
              collapsed={tab.skillSelectCollapsed}
              cells={tab.cells}
              loadGemStates={loadGemStates}
              onSelectGroup={(next) => {
                tab.inspected.setTarget(next);
              }}
              onUpdateChoices={onUpdateChoices}
              onChangeOptions={tab.handleChangeOptions}
              onCollapse={tab.handleCollapse}
              onOpenLibrary={handleOpenLibrary}
            />
          )}
        </CalcSections>
      </div>
      {tab.inspected.cellBreakdown !== undefined && tab.activeCell !== undefined && (
        <CellBreakdownPanel
          breakdown={tab.inspected.cellBreakdown}
          anchorRect={tab.anchorElement?.getBoundingClientRect()}
          anchorElement={tab.anchorElement}
          pinned={tab.pinnedCell !== undefined}
          build={build}
          tree={tree}
          onDismiss={tab.handleDismissCell}
        />
      )}
      <CalcsLibraryModal
        library={openLibrary}
        build={build}
        listMonsters={listMonsters}
        onSetMonsterLibrary={onSetMonsterLibrary}
        onClose={() => {
          setOpenLibrary(undefined);
        }}
      />
    </section>
  );
}

export { CalcsTab };
export type { CalcsTabProps };
