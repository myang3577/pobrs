// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { GAME_LABELS } from "../../shared/game-labels";
import type { Game } from "../../backend/types";
import type { JSX } from "react";
import { statusBadge } from "../../shared/status-badge";
import { useState } from "react";

interface DataDirFormProps {
  readonly game: Game;
  readonly loaded: boolean;
  /** The directory that an earlier launch loaded. It fills the input until the user types. */
  readonly rememberedDir: string | undefined;
  /** Why the remembered directory did not load at startup. */
  readonly restoreError: string | undefined;
  readonly onBrowse: () => Promise<string | undefined>;
  readonly onLoadData: (game: Game, dir: string) => Promise<void>;
}

/** Directory input and load button for the game data of one game. */
function DataDirForm({
  game,
  loaded,
  rememberedDir,
  restoreError,
  onBrowse,
  onLoadData,
}: DataDirFormProps): JSX.Element {
  const [typedDir, setTypedDir] = useState<string>();
  const dir = typedDir ?? rememberedDir ?? "";
  const label = GAME_LABELS[game];
  const badge = statusBadge(loaded, "Loaded", "Not Loaded");
  async function handleBrowse(): Promise<void> {
    const picked = await onBrowse();
    if (picked !== undefined) {
      setTypedDir(picked);
    }
  }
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
            setTypedDir(event.target.value);
          }}
        />
      </label>
      <button
        type="button"
        aria-label={`Browse ${label} data directory`}
        onClick={() => {
          void handleBrowse();
        }}
      >
        Browse…
      </button>
      <button type="submit">Load {label} data</button>
      <span className={`badge ${badge.className}`}>{badge.label}</span>
      {restoreError !== undefined && !loaded && (
        <p role="alert" className="banner error">
          The remembered {label} data directory did not load: {restoreError}
        </p>
      )}
    </form>
  );
}

export { DataDirForm };
