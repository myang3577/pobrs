// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AppStatus, BuildView, Game, IpcClient } from "./backend/types";
import { useCallback, useState } from "react";
import { AppSidebar } from "./sidebar/AppSidebar";
import { AssetManifestProvider } from "./assets/ui-art/AssetManifestProvider";
import { Header } from "./header/Header";
import type { JSX } from "react";
import { OpenedLinkImport } from "./tabs/import/OpenedLinkImport";
import type { Tab } from "./workspace/Workspace";
import { UnsavedChanges } from "./header/modals/UnsavedChanges";
import { Workspace } from "./workspace/Workspace";
import { useShellActions } from "./state/shell/use-shell-actions";
import { useWorkbench } from "./state/use-workbench";

interface AppProps {
  readonly client: IpcClient;
}

/** The build of the active game. `undefined` when the imported build is of the other game. */
function buildOfGame(build: BuildView | undefined, game: Game): BuildView | undefined {
  if (build?.game === game) {
    return build;
  }
  return undefined;
}

/**
 * The tab to open at startup. The passive tree, unless the active game has no game data: then
 * the Import tab, which loads data and shows why data did not load.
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
  /** Selects a stat. Without a stat, it closes the breakdown. */
  readonly selectCalcsStat: (stat?: string) => void;
} {
  const [selectedTab, setSelectedTab] = useState<Tab>();
  if (selectedTab === undefined && status !== undefined) {
    setSelectedTab(startupTab(status));
  }
  const tab = selectedTab ?? "Tree";
  const [calcsStat, setCalcsStat] = useState<string>();
  const selectCalcsStat = useCallback((stat?: string) => {
    setCalcsStat(stat);
  }, []);
  return { calcsStat, selectCalcsStat, setTab: setSelectedTab, tab };
}

/** Root desktop workbench for PoE 1 and PoE 2. */
function App({ client }: AppProps): JSX.Element {
  const workbench = useWorkbench(client);
  const game = workbench.status?.active_game ?? "poe1";
  const build = buildOfGame(workbench.build, game);
  const { calcsStat, selectCalcsStat, setTab, tab } = useWorkspaceTab(workbench.status);
  const shell = useShellActions({ game, setTab, workbench });
  const { guard, imports } = shell;

  return (
    <AssetManifestProvider
      game={game}
      manifest={workbench.assetManifest}
      assetRevision={workbench.assetRevision}
      treeVersion={workbench.tree?.version}
    >
      <div className="app-shell">
        <Header
          status={workbench.status}
          isMock={workbench.isMock}
          build={build}
          tree={workbench.tree}
          edits={workbench.edits}
          savedBuilds={workbench.savedBuilds}
          allocMode={shell.allocMode}
          onCycleAllocMode={shell.handleCycleAllocMode}
          onSwitchGame={shell.handleSwitchGame}
          onOpenImport={() => {
            setTab("Import");
          }}
          onNewBuild={shell.handleNewBuild}
          hasUnsavedChanges={shell.hasUnsavedChanges}
          onGuardedLoad={shell.handleGuardedLoad}
          buildsOpen={shell.buildsOpen}
          buildsBanner={shell.buildsBanner}
          onBuildsOpenChange={shell.handleBuildsOpenChange}
          xmlFiles={{
            onGuardedOpen: shell.handleGuardedImportFile,
            onOpen: workbench.handleImportFile,
            onPickPath: workbench.pickPath,
            onSave: workbench.handleExportFile,
          }}
          onOpenUrl={async (url) => workbench.openExternalUrl(url)}
        />
        <div className="app-body">
          <AppSidebar tab={tab} onSelectTab={setTab} build={build} workbench={workbench} />
          <main className="workspace">
            {tab !== "Import" && workbench.error !== "" && (
              <p role="alert" className="banner error">
                {workbench.error}
              </p>
            )}
            <Workspace
              tab={tab}
              build={build}
              workbench={workbench}
              allocMode={shell.allocMode}
              onAllocMode={shell.handleAllocMode}
              calcsStat={calcsStat}
              onCalcsStatChange={selectCalcsStat}
              onImport={imports.handleImport}
              onCompareImport={imports.handleCompareImport}
              focusImport={imports.focusImport}
              onImportFocused={imports.handleImportFocused}
            />
          </main>
        </div>
        <OpenedLinkImport
          links={workbench}
          onImport={(code, importLink) => {
            imports.handleImport(code, "new", importLink);
          }}
        />
        <UnsavedChanges
          guard={guard}
          workbench={workbench}
          onGuardedLoad={shell.handleGuardedLoad}
        />
      </div>
    </AssetManifestProvider>
  );
}

export { App };
