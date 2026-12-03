// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { GAME_LABELS } from "../game-labels";
import type { Game } from "../backend/types";
import type { JSX } from "react";
import { statusBadge } from "../status-badge";
import { useState } from "react";

interface DataDirFormProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly onLoadData: (game: Game, dir: string) => Promise<void>;
}

/** Directory input and load button for the game data of one game. */
function DataDirForm({ game, loaded, onLoadData }: DataDirFormProps): JSX.Element {
  const [dir, setDir] = useState("");
  const label = GAME_LABELS[game];
  const badge = statusBadge(loaded, "Loaded", "Not Loaded");
  return (
    <form
      className="form-row"
      onSubmit={(event) => {
        event.preventDefault();
        void onLoadData(game, dir.trim());
      }}
    >
      <label>
        {label} data directory
        <input
          type="text"
          value={dir}
          placeholder="/path/to/exported/data"
          onChange={(event) => {
            setDir(event.target.value);
          }}
        />
      </label>
      <button type="submit">Load {label} data</button>
      <span className={`badge ${badge.className}`}>{badge.label}</span>
    </form>
  );
}

export { DataDirForm };
