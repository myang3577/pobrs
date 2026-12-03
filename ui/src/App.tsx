import type { AppStatus, Game, GameInfo } from "./api";
import { createDefaultStatus, selectGame } from "./api";
import { useCallback, useState } from "react";
import type { JSX } from "react";

interface AppProps {
  readonly initialStatus?: AppStatus;
}

function formatGameLabel(game: Game): string {
  if (game === "poe1") {
    return "Path of Exile 1";
  }
  return "Path of Exile 2";
}

function activeGameInfo(status: AppStatus): GameInfo {
  if (status.active_game === "poe1") {
    return status.poe1;
  }
  return status.poe2;
}

/** Root desktop shell providing unified PoE 1 and PoE 2 game switching. */
function App({ initialStatus }: AppProps): JSX.Element {
  const [status, setStatus] = useState<AppStatus>(() => initialStatus ?? createDefaultStatus());

  const handleSelectPoe1 = useCallback((): void => {
    setStatus((prev: AppStatus) => selectGame(prev, "poe1"));
  }, []);

  const handleSelectPoe2 = useCallback((): void => {
    setStatus((prev: AppStatus) => selectGame(prev, "poe2"));
  }, []);

  const activeInfo = activeGameInfo(status);
  const activeLabel = formatGameLabel(status.active_game);

  return (
    <main className="app-shell">
      <header className="app-header">
        <h1>pobrs</h1>
        <nav aria-label="Game switcher" className="game-switcher">
          <button
            type="button"
            aria-pressed={status.active_game === "poe1"}
            onClick={handleSelectPoe1}
          >
            Path of Exile 1
          </button>
          <button
            type="button"
            aria-pressed={status.active_game === "poe2"}
            onClick={handleSelectPoe2}
          >
            Path of Exile 2
          </button>
        </nav>
      </header>
      <section aria-label="Active workspace" className="workspace-panel">
        <h2>{activeLabel}</h2>
        <dl className="metadata-list">
          <dt>Target passive tree</dt>
          <dd>{activeInfo.target_tree_version}</dd>
          <dt>Upstream reference</dt>
          <dd>{activeInfo.upstream_repo}</dd>
        </dl>
      </section>
    </main>
  );
}

export { App };
