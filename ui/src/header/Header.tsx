// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { AppStatus, BuildSummary, BuildView, ExportedBuild, Game } from "../backend/types";
import { GAMES, GAME_LABELS } from "../game-labels";
import type { BuildEdits } from "../state/use-build-edits";
import { BuildHeaderControls } from "./BuildHeaderControls";
import { BuildsModal } from "./BuildsModal";
import { ExportModal } from "./ExportModal";
import { HistoryButtons } from "./HistoryButtons";
import type { JSX } from "react";
import type { SavedBuilds } from "../state/use-workbench";
import { statusBadge } from "../status-badge";
import { useState } from "react";

interface HeaderProps {
  readonly status: AppStatus | undefined;
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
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
  build,
  edits,
  savedBuilds,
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
        {badge !== "" && <span className="badge build-badge">{badge}</span>}
        <span className={`badge data-status ${data.className}`}>Game data: {data.label}</span>
        <div className="header-actions">
          <button type="button" onClick={onNewBuild}>
            New Build
          </button>
          <HistoryButtons build={build} edits={edits} />
          <button
            type="button"
            onClick={() => {
              setBuildsOpen(true);
            }}
          >
            Builds
          </button>
          <button type="button" onClick={onOpenImport}>
            Import Build
          </button>
          <button
            type="button"
            disabled={build === undefined}
            onClick={() => {
              void openExport();
            }}
          >
            Export
          </button>
          <button type="button" onClick={onOpenImport}>
            Load Data
          </button>
        </div>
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
