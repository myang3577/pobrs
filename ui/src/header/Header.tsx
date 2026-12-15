// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { AllocMode, AppStatus, BuildView, Game, TreeGraphView } from "../backend/types";
import type { ComponentProps, JSX } from "react";
import { GAMES, GAME_LABELS } from "../shared/game-labels";
import type { BuildEdits } from "../state/edits/use-build-edits";
import { BuildHeaderControls } from "./character/BuildHeaderControls";
import { BuildsModal } from "./modals/builds/BuildsModal";
import { HeaderActions } from "./HeaderActions";
import { SaveAsModal } from "./modals/SaveAsModal";
import type { SavedBuilds } from "../state/saved-builds/use-saved-builds";
import { useState } from "react";

interface HeaderProps {
  readonly status: AppStatus | undefined;
  /** `true` when the app runs on the demo backend and not on the Rust engine. */
  readonly isMock: boolean;
  readonly build: BuildView | undefined;
  /** The passive tree of the active game. `undefined` before the game data loads. */
  readonly tree: TreeGraphView | undefined;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  /** Active passive allocation mode (`PoE` 2 weapon sets). */
  readonly allocMode?: AllocMode | undefined;
  /** Cycles `PoE` 2 passive allocation mode when the point display is clicked. */
  readonly onCycleAllocMode?: (() => void) | undefined;
  readonly onSwitchGame: (game: Game) => void;
  /** Opens the Import/Export tab, where game data loads. */
  readonly onOpenImport: () => void;
  /** Starts a clean build of the active game. */
  readonly onNewBuild: () => void;
  /** Whether a load drops changes of the active build. */
  readonly hasUnsavedChanges: () => boolean;
  /** Guarded load callback invoked when loading a saved build over unsaved changes. */
  readonly onGuardedLoad: (name: string) => void;
  /** Whether the Saved builds dialog is open. */
  readonly buildsOpen: boolean;
  /** Banner to show when the Saved builds dialog opens after a guarded XML open. */
  readonly buildsBanner?: ComponentProps<typeof BuildsModal>["initialBanner"];
  readonly onBuildsOpenChange: (open: boolean) => void;
  /** The build XML files of the Saved builds dialog. */
  readonly xmlFiles: NonNullable<ComponentProps<typeof BuildsModal>["xmlFiles"]>;
  /** Opens a poe.ninja page in the browser of the system. */
  readonly onOpenUrl: (url: string) => Promise<void>;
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

/**
 * The one-row top bar, like upstream `Build.lua`: game switcher, build file actions, build name,
 * and character controls. A warning shows only when the game data is not loaded.
 */
function Header({
  status,
  isMock,
  build,
  tree,
  edits,
  savedBuilds,
  allocMode,
  onCycleAllocMode,
  onSwitchGame,
  onOpenImport,
  onNewBuild,
  hasUnsavedChanges,
  onGuardedLoad,
  buildsOpen,
  buildsBanner,
  onBuildsOpenChange,
  xmlFiles,
  onOpenUrl,
}: HeaderProps): JSX.Element {
  const game = status?.active_game ?? "poe1";
  const missingData = status !== undefined && !status.loaded_games.includes(game);
  const [saveAsOpen, setSaveAsOpen] = useState(false);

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
        tree={tree}
        edits={edits}
        savedBuilds={savedBuilds}
        onOpenBuilds={() => {
          onBuildsOpenChange(true);
        }}
        onOpenSaveAs={() => {
          setSaveAsOpen(true);
        }}
        onOpenUrl={onOpenUrl}
      />
      {build !== undefined && (
        <BuildHeaderControls
          build={build}
          edits={edits}
          ascendancies={tree?.ascendancies}
          allocMode={allocMode}
          onCycleAllocMode={onCycleAllocMode}
        />
      )}
      {missingData && (
        <div className="header-end">
          <button type="button" className="badge warn data-status" onClick={onOpenImport}>
            Game data: Not Loaded
          </button>
        </div>
      )}
      {saveAsOpen && build !== undefined && (
        <SaveAsModal
          savedBuilds={savedBuilds}
          activeBuildName={build.active_build_name}
          onClose={() => {
            setSaveAsOpen(false);
          }}
        />
      )}
      {buildsOpen && (
        <BuildsModal
          game={game}
          savedBuilds={savedBuilds}
          canSave={build !== undefined}
          activeBuildName={build?.active_build_name ?? null}
          hasUnsavedChanges={hasUnsavedChanges}
          onGuardedLoad={onGuardedLoad}
          onNewBuild={onNewBuild}
          xmlFiles={xmlFiles}
          initialBanner={buildsBanner}
          onClose={() => {
            onBuildsOpenChange(false);
          }}
        />
      )}
    </header>
  );
}

export { Header };
