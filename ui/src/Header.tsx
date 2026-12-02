// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { AppStatus, BuildSummary, Game } from "./backend/types";
import { GAMES, GAME_LABELS } from "./game-labels";
import type { JSX } from "react";
import { statusBadge } from "./status-badge";

interface HeaderProps {
  readonly status: AppStatus | undefined;
  readonly onSwitchGame: (game: Game) => void;
  readonly onOpenImport: () => void;
}

/** Build badge text, or an empty string when the build is of another game. */
function buildBadge(build: BuildSummary | null | undefined, game: Game): string {
  if (build?.game !== game) {
    return "";
  }
  const name = [build.class_name, build.ascend_class_name].filter(Boolean).join(" / ");
  return `${name || "Unknown class"} · Lv ${build.level}`;
}

/** Title, game switcher, build badge, data status, and quick actions. */
function Header({ status, onSwitchGame, onOpenImport }: HeaderProps): JSX.Element {
  const game = status?.active_game ?? "poe1";
  const data = statusBadge(status?.loaded_games.includes(game) ?? false, "Loaded", "Not Loaded");
  const badge = buildBadge(status?.active_build, game);
  return (
    <header className="app-header">
      <h1>pobrs</h1>
      <div role="group" aria-label="Game switcher" className="game-switcher">
        {GAMES.map((candidate) => (
          <button
            key={candidate}
            type="button"
            aria-pressed={game === candidate}
            onClick={() => {
              onSwitchGame(candidate);
            }}
          >
            {GAME_LABELS[candidate]}
          </button>
        ))}
      </div>
      {badge !== "" && <span className="badge build-badge">{badge}</span>}
      <span className={`badge data-status ${data.className}`}>Game data: {data.label}</span>
      <div className="header-actions">
        <button type="button" onClick={onOpenImport}>
          Import Build
        </button>
        <button type="button" onClick={onOpenImport}>
          Load Data
        </button>
      </div>
    </header>
  );
}

export { Header };
