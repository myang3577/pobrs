// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { AppStatus, BuildSummary, BuildView, ExportedBuild, Game } from "../backend/types";
import { GAMES, GAME_LABELS } from "../game-labels";
import type { BuildEdits } from "../state/use-build-edits";
import { BuildHeaderControls } from "./BuildHeaderControls";
import { BuildsModal } from "./BuildsModal";
import { ExportModal } from "./ExportModal";
import { HeaderActions } from "./HeaderActions";
import type { HeaderActionsProps } from "./HeaderActions";
import type { JSX } from "react";
import type { SavedBuilds } from "../state/use-saved-builds";
import { statusBadge } from "../status-badge";
import { useState } from "react";

interface HeaderProps {
  readonly status: AppStatus | undefined;
  /** `true` when the app runs on the demo backend and not on the Rust engine. */
  readonly isMock: boolean;
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  readonly comparison: HeaderActionsProps["comparison"];
  readonly onSwitchGame: (game: Game) => void;
  readonly onOpenImport: () => void;
  /** Starts a clean build of the active game. */
  readonly onNewBuild: () => void;
}

/** Build badge text, or an empty string when the build is of another game. */
function buildBadge(
  build: BuildView | undefined,
  summary: BuildSummary | null | undefined,
  game: Game,
): string {
  const source = build ?? summary;
  if (source?.game !== game) {
    return "";
  }
  const name = [source.class_name, source.ascend_class_name].filter(Boolean).join(" / ");
  return `${name || "Unknown class"} · Lv ${source.level}`;
}

/** Title, game switcher, build badge, inline character editors, data status, and actions. */
function Header({
  status,
  isMock,
  build,
  edits,
  savedBuilds,
  comparison,
  onSwitchGame,
  onOpenImport,
  onNewBuild,
}: HeaderProps): JSX.Element {
  const game = status?.active_game ?? "poe1";
  const data = statusBadge(status?.loaded_games.includes(game) ?? false, "Loaded", "Not Loaded");
  const badge = buildBadge(build, status?.active_build, game);
  // The modal keeps its own export, so a later edit cannot unmount it or open it again.
  const [modalExport, setModalExport] = useState<ExportedBuild>();
  const [buildsOpen, setBuildsOpen] = useState(false);
  async function openExport(): Promise<void> {
    setModalExport(await edits.exportBuild());
  }
  return (
    <header className="app-header">
      <div className="header-row">
        <h1>pobrs</h1>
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
        {isMock && (
          <span
            className="badge warn mock-badge"
            title="Demo data in the browser. The desktop app (task dev:desktop) uses the real Rust calculations and passive trees."
          >
            Mock Data
          </span>
        )}
        {badge !== "" && <span className="badge build-badge">{badge}</span>}
        <span className={`badge data-status ${data.className}`}>Game data: {data.label}</span>
        <HeaderActions
          game={game}
          build={build}
          edits={edits}
          comparison={comparison}
          onNewBuild={onNewBuild}
          onOpenBuilds={() => {
            setBuildsOpen(true);
          }}
          onOpenImport={onOpenImport}
          onOpenExport={() => {
            void openExport();
          }}
        />
      </div>
      {build !== undefined && <BuildHeaderControls build={build} edits={edits} />}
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
          onClose={() => {
            setBuildsOpen(false);
          }}
        />
      )}
    </header>
  );
}

export { Header };
