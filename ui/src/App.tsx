// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, unicorn/no-null */

import type { AppStatus, BuildView, Game, IpcClient } from "./backend/types";
import { TABS, Workspace } from "./Workspace";
import { hasUnsavedWork, useUnsavedGuard } from "./state/use-unsaved-guard";
import { useCallback, useState } from "react";
import { AssetManifestProvider } from "./assets/ui-art/AssetManifestProvider";
import { DiscardChangesModal } from "./header/modals/DiscardChangesModal";
import { Header } from "./header/Header";
import type { JSX } from "react";
import { Sidebar } from "./sidebar/Sidebar";
import type { Tab } from "./Workspace";
import { useBaselineComparison } from "./state/use-baseline-comparison";
import { useWorkbench } from "./state/use-workbench";

interface AppProps {
  /** Backend client. Defaults to the Tauri backend, or the in-memory mock outside Tauri. */
  readonly client?: IpcClient;
}

/** The build of the active game. `undefined` when the imported build is of the other game. */
function buildOfGame(build: BuildView | undefined, game: Game): BuildView | undefined {
  if (build?.game === game) {
    return build;
  }
  return undefined;
}

/** The sidebar marks the stat of the open breakdown only while the Calcs tab shows it. */
function shownStat(tab: Tab, stat: string | undefined): string | undefined {
  if (tab !== "Calcs") {
    return undefined;
  }
  return stat;
}

const INITIAL_RESET = 0;
const RESET_STEP = 1;

/**
 * The tab to open at startup. The passive tree, unless the active game has no game data: then
 * the Import tab, which loads data and shows why remembered data did not load.
 */
function startupTab(status: AppStatus): Tab {
  if (status.loaded_games.includes(status.active_game)) {
    return "Tree";
  }
  return "Import";
}

/** The selected tab and the stat whose breakdown the Calcs tab shows. */
function useWorkspaceTab(status: AppStatus | undefined): {
  readonly tab: Tab;
  readonly setTab: (tab: Tab) => void;
  readonly calcsStat: string | undefined;
  /** Increments when the sidebar opens a stat breakdown so Calcs resets to Main Skill. */
  readonly calcsTargetReset: number;
  /** Selects a stat. Without a stat, it closes the breakdown. */
  readonly selectCalcsStat: (stat?: string) => void;
  /** Opens the breakdown of a stat in the Calcs tab. */
  readonly inspectStat: (stat: string) => void;
  /** Stat that the sidebar marks as open. */
  readonly sidebarStat: string | undefined;
} {
  const [selectedTab, setSelectedTab] = useState<Tab>();
  if (selectedTab === undefined && status !== undefined) {
    setSelectedTab(startupTab(status));
  }
  const tab = selectedTab ?? "Tree";
  const [calcsStat, setCalcsStat] = useState<string>();
  const [calcsTargetReset, setCalcsTargetReset] = useState(INITIAL_RESET);
  const selectCalcsStat = useCallback((stat?: string) => {
    setCalcsStat(stat);
  }, []);
  const inspectStat = useCallback((stat: string) => {
    setCalcsStat(stat);
    setCalcsTargetReset((count) => count + RESET_STEP);
    setSelectedTab("Calcs");
  }, []);
  const sidebarStat = shownStat(tab, calcsStat);
  return {
    calcsStat,
    calcsTargetReset,
    inspectStat,
    selectCalcsStat,
    setTab: setSelectedTab,
    sidebarStat,
    tab,
  };
}

function renderTabBar(activeTab: Tab, onSelect: (next: Tab) => void): JSX.Element {
  return (
    <div role="tablist" aria-label="Workspace tabs" className="tabs">
      {TABS.map((name) => (
        <button
          key={name}
          type="button"
          role="tab"
          aria-selected={activeTab === name}
          onClick={() => {
            onSelect(name);
          }}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

/** Root desktop workbench for PoE 1 and PoE 2. */
function App({ client }: AppProps): JSX.Element {
  const workbench = useWorkbench(client);
  const game = workbench.status?.active_game ?? "poe1";
  const build = buildOfGame(workbench.build, game);
  const comparison = useBaselineComparison(game);
  const guard = useUnsavedGuard(workbench.build?.is_dirty ?? false);
  const { calcsStat, calcsTargetReset, inspectStat, selectCalcsStat, setTab, sidebarStat, tab } =
    useWorkspaceTab(workbench.status);

  return (
    <AssetManifestProvider
      game={game}
      manifest={workbench.assetManifest}
      assetRevision={workbench.assetRevision}
    >
      <div className="app-shell">
        <Header
          status={workbench.status}
          isMock={workbench.isMock}
          build={build}
          edits={workbench.edits}
          savedBuilds={workbench.savedBuilds}
          comparison={comparison}
          onSwitchGame={(next) => {
            if (next === game) {
              return;
            }
            guard.request(() => {
              void workbench.handleSwitchGame(next);
            }, hasUnsavedWork(workbench));
          }}
          onOpenImport={() => {
            setTab("Import");
          }}
          onNewBuild={() => {
            guard.request(() => {
              void workbench.handleNewBuild(game);
            });
          }}
          onGuardedLoad={(name) => {
            guard.request(() => {
              void workbench.savedBuilds.loadWithBanner(name);
            });
          }}
        />
        <div className="app-body">
          <Sidebar
            game={game}
            build={build}
            baseline={comparison.baseline?.stats}
            toggles={workbench.edits}
            onInspectStat={inspectStat}
            inspectedStat={sidebarStat}
            getStatBreakdown={workbench.getStatBreakdown}
            buildRevision={workbench.buildRevision}
          />
          <main className="workspace">
            {renderTabBar(tab, setTab)}
            {tab !== "Import" && workbench.error !== "" && (
              <p role="alert" className="banner error">
                {workbench.error}
              </p>
            )}
            <Workspace
              tab={tab}
              build={build}
              baseline={comparison.baseline?.stats}
              workbench={workbench}
              calcsStat={calcsStat}
              calcsTargetReset={calcsTargetReset}
              onCalcsStatChange={selectCalcsStat}
              onImport={(input) => {
                guard.request(() => {
                  void workbench.handleImport(input);
                });
              }}
              onImportFile={(path) => {
                guard.request(() => {
                  void workbench.handleImportFile(path);
                });
              }}
            />
          </main>
        </div>
        {guard.pending !== undefined && (
          <DiscardChangesModal
            activeBuildName={workbench.build?.active_build_name ?? null}
            onConfirm={() => {
              guard.confirm();
            }}
            onCancel={() => {
              guard.cancel();
            }}
          />
        )}
      </div>
    </AssetManifestProvider>
  );
}

export { App };
