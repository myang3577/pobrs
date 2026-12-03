// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game, IpcClient } from "./backend/types";
import { TABS, Workspace } from "./Workspace";
import { useMemo, useState } from "react";
import { Header } from "./header/Header";
import type { JSX } from "react";
import { Sidebar } from "./sidebar/Sidebar";
import type { Tab } from "./Workspace";
import { createIpcClient } from "./backend/ipc";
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

/** Root desktop workbench for PoE 1 and PoE 2. */
function App({ client }: AppProps): JSX.Element {
  const backend = useMemo(() => client ?? createIpcClient(), [client]);
  const workbench = useWorkbench(backend);
  const [tab, setTab] = useState<Tab>("Import");
  const game = workbench.status?.active_game ?? "poe1";
  const build = buildOfGame(workbench.build, game);
  const comparison = useBaselineComparison(game);

  return (
    <div className="app-shell">
      <Header
        status={workbench.status}
        isMock={backend.isMock}
        build={build}
        edits={workbench.edits}
        savedBuilds={workbench.savedBuilds}
        comparison={comparison}
        onSwitchGame={(next) => {
          void workbench.handleSwitchGame(next);
        }}
        onOpenImport={() => {
          setTab("Import");
        }}
        onNewBuild={() => {
          void workbench.handleNewBuild(game);
        }}
      />
      <div className="app-body">
        <Sidebar
          game={game}
          build={build}
          baseline={comparison.baseline?.stats}
          onToggleFlask={workbench.edits.handleToggleFlask}
        />
        <main className="workspace">
          <div role="tablist" aria-label="Workspace tabs" className="tabs">
            {TABS.map((name) => (
              <button
                key={name}
                type="button"
                role="tab"
                aria-selected={tab === name}
                onClick={() => {
                  setTab(name);
                }}
              >
                {name}
              </button>
            ))}
          </div>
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
          />
        </main>
      </div>
    </div>
  );
}

export { App };
