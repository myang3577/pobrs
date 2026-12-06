// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AppStatus, BuildView, ExportedBuild, Game, PickRequest } from "../../backend/types";
import { GAMES, GAME_LABELS } from "../../game-labels";
import { DataDirForm } from "./DataDirForm";
import { ExportSection } from "./ExportSection";
import type { JSX } from "react";
import { WarningList } from "../WarningList";
import { useState } from "react";

/** Native file and directory picker actions used by the Import tab. */
interface ImportFiles {
  readonly onPickPath: (request: PickRequest) => Promise<string | undefined>;
  readonly onImportFile: (path: string) => void;
  readonly onExportFile: (path: string) => Promise<void>;
}

interface ImportTabProps {
  readonly status: AppStatus | undefined;
  readonly build: BuildView | undefined;
  readonly error: string;
  readonly notice: string;
  readonly exported: ExportedBuild | undefined;
  readonly files: ImportFiles;
  readonly onExport: () => Promise<boolean>;
  readonly onImport: (input: string) => void;
  readonly onLoadData: (game: Game, dir: string) => Promise<void>;
}

/** Build import and game data loading. */
function ImportTab({
  status,
  build,
  error,
  notice,
  exported,
  files,
  onExport,
  onImport,
  onLoadData,
}: ImportTabProps): JSX.Element {
  const [input, setInput] = useState("");

  async function handleOpenXmlFile(): Promise<void> {
    const path = await files.onPickPath({ kind: "open-xml", title: "Open build XML file" });
    if (path !== undefined) {
      files.onImportFile(path);
    }
  }

  async function handleSaveXmlFile(): Promise<void> {
    const path = await files.onPickPath({ kind: "save-xml", title: "Save build XML file" });
    if (path !== undefined) {
      await files.onExportFile(path);
    }
  }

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
          onImport(input);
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
        <div className="import-actions">
          <button type="submit" disabled={input.trim() === ""}>
            Import
          </button>
          <button
            type="button"
            onClick={() => {
              void handleOpenXmlFile();
            }}
          >
            Open XML file…
          </button>
        </div>
      </form>
      <ExportSection
        hasBuild={build !== undefined}
        exported={exported}
        onExport={onExport}
        onSaveXmlFile={handleSaveXmlFile}
      />
      <h2>Game data</h2>
      {GAMES.map((game) => (
        <DataDirForm
          key={game}
          game={game}
          loaded={status?.loaded_games.includes(game) ?? false}
          rememberedDir={status?.[`${game}_data_dir`] ?? undefined}
          restoreError={status?.restore_errors.find((entry) => entry.game === game)?.message}
          onBrowse={async () =>
            files.onPickPath({
              kind: "directory",
              title: `Select ${GAME_LABELS[game]} data directory`,
            })
          }
          onLoadData={onLoadData}
        />
      ))}
    </section>
  );
}

export { ImportTab };
