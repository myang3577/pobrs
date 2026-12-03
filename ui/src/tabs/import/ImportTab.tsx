// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AppStatus, BuildView, ExportedBuild, Game } from "../../backend/types";
import { DataDirForm } from "./DataDirForm";
import { ExportSection } from "./ExportSection";
import { GAMES } from "../../game-labels";
import type { JSX } from "react";
import { WarningList } from "../WarningList";
import { useState } from "react";

interface ImportTabProps {
  readonly status: AppStatus | undefined;
  readonly build: BuildView | undefined;
  readonly error: string;
  readonly notice: string;
  readonly exported: ExportedBuild | undefined;
  readonly onExport: () => Promise<boolean>;
  readonly onImport: (input: string) => Promise<void>;
  readonly onLoadData: (game: Game, dir: string) => Promise<void>;
}

/** Build import and game data loading. */
function ImportTab({
  status,
  build,
  error,
  notice,
  exported,
  onExport,
  onImport,
  onLoadData,
}: ImportTabProps): JSX.Element {
  const [input, setInput] = useState("");
  return (
    <section aria-label="Import" className="tab-panel">
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      {notice !== "" && (
        <p role="status" className="banner info">
          {notice}
        </p>
      )}
      <WarningList warnings={build?.warnings ?? []} />
      <h2>Import build</h2>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void onImport(input);
        }}
      >
        <label>
          Build share code or XML
          <textarea
            rows={8}
            value={input}
            placeholder="Paste a PoB share code or <PathOfBuilding> XML"
            onChange={(event) => {
              setInput(event.target.value);
            }}
          />
        </label>
        <button type="submit" disabled={input.trim() === ""}>
          Import
        </button>
      </form>
      <ExportSection hasBuild={build !== undefined} exported={exported} onExport={onExport} />
      <h2>Game data</h2>
      {GAMES.map((game) => (
        <DataDirForm
          key={game}
          game={game}
          loaded={status?.loaded_games.includes(game) ?? false}
          rememberedDir={status?.[`${game}_data_dir`] ?? undefined}
          restoreError={status?.restore_errors.find((entry) => entry.game === game)?.message}
          onLoadData={onLoadData}
        />
      ))}
    </section>
  );
}

export { ImportTab };
