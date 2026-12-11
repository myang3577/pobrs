// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { AppStatus, BuildView, ExportedBuild, Game, TreeGraphView } from "../backend/types";
import { GAMES, GAME_LABELS } from "../shared/game-labels";
import type { BuildEdits } from "../state/use-build-edits";
import { BuildHeaderControls } from "./character/BuildHeaderControls";
import { BuildsModal } from "./modals/BuildsModal";
import { ExportModal } from "./modals/ExportModal";
import { HeaderActions } from "./HeaderActions";
import type { JSX } from "react";
import type { SavedBuilds } from "../state/saved-builds/use-saved-builds";
import { ShortcutsHelp } from "./ShortcutsHelp";
import { useState } from "react";

interface HeaderProps {
  readonly status: AppStatus | undefined;
  /** `true` when the app runs on the demo backend and not on the Rust engine. */
  readonly isMock: boolean;
  readonly build: BuildView | undefined;
  /** Ascendancies and bloodlines of the active tree. */
  readonly ascendancies?: TreeGraphView["ascendancies"];
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  readonly onSwitchGame: (game: Game) => void;
  /** Opens the Import/Export tab, where game data loads. */
  readonly onOpenImport: () => void;
  /** Starts a clean build of the active game. */
  readonly onNewBuild: () => void;
  /** Guarded load callback invoked when loading a saved build over unsaved changes. */
  readonly onGuardedLoad: (name: string) => void;
}

/** The PoE 1 and PoE 2 buttons. Only a click on the other game switches. */
function gameSwitcher(game: Game, onSwitchGame: (game: Game) => void): JSX.Element {
  return (
    <div role="group" aria-label="Game switcher" className="game-switcher">
      {GAMES.map((candidate) => (
        <button
          key={candidate}
          type="button"
          aria-pressed={game === candidate}
          onClick={() => {
            if (candidate !== game) {
              onSwitchGame(candidate);
            }
          }}
        >
          {GAME_LABELS[candidate]}
        </button>
      ))}
    </div>
  );
}

/** The build name. It is orange with a dot while the build has unsaved changes. */
function buildNameBadge(build: BuildView): JSX.Element {
  const name = build.active_build_name ?? "Untitled";
  return (
    <>
      <span className="badge build-name" data-dirty={build.is_dirty} title={name}>
        {name}
      </span>
      {build.is_dirty && (
        <span className="visually-hidden" role="status">
          Unsaved changes
        </span>
      )}
    </>
  );
}

/**
 * The one-row top bar, like upstream `Build.lua`: game switcher, build file actions, build name,
 * character controls, export, and help. A warning shows only when the game data is not loaded.
 */
function Header({
  status,
  isMock,
  build,
  ascendancies,
  edits,
  savedBuilds,
  onSwitchGame,
  onOpenImport,
  onNewBuild,
  onGuardedLoad,
}: HeaderProps): JSX.Element {
  const game = status?.active_game ?? "poe1";
  const missingData = status !== undefined && !status.loaded_games.includes(game);
  // The modal keeps its own export, so a later edit cannot unmount it or open it again.
  const [modalExport, setModalExport] = useState<ExportedBuild>();
  const [buildsOpen, setBuildsOpen] = useState(false);
  async function openExport(): Promise<void> {
    setModalExport(await edits.exportBuild());
  }
  return (
    <header className="app-header">
      {gameSwitcher(game, onSwitchGame)}
      {isMock && (
        <span
          className="badge warn mock-badge"
          title="Demo data in the browser. The desktop app (task dev:desktop) uses the real Rust calculations and passive trees."
        >
          Mock Data
        </span>
      )}
      <HeaderActions
        build={build}
        edits={edits}
        savedBuilds={savedBuilds}
        onNewBuild={onNewBuild}
        onOpenBuilds={() => {
          setBuildsOpen(true);
        }}
      />
      {build !== undefined && buildNameBadge(build)}
      {build !== undefined && (
        <BuildHeaderControls build={build} edits={edits} ascendancies={ascendancies} />
      )}
      <div className="header-end">
        {missingData && (
          <button type="button" className="badge warn data-status" onClick={onOpenImport}>
            Game data: Not Loaded
          </button>
        )}
        <button
          type="button"
          disabled={build === undefined}
          onClick={() => {
            void openExport();
          }}
        >
          Export
        </button>
        <ShortcutsHelp />
      </div>
      {modalExport !== undefined && (
        <ExportModal
          exported={modalExport}
          onClose={() => {
            setModalExport(undefined);
          }}
        />
      )}
      {buildsOpen && (
        <BuildsModal
          savedBuilds={savedBuilds}
          canSave={build !== undefined}
          activeBuildName={build?.active_build_name ?? null}
          isDirty={build?.is_dirty ?? false}
          onGuardedLoad={onGuardedLoad}
          onClose={() => {
            setBuildsOpen(false);
          }}
        />
      )}
    </header>
  );
}

export { Header };
