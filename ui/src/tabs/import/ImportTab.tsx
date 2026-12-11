// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AppStatus, BuildView, ExportedBuild, Game, PickRequest } from "../../backend/types";
import { GAMES, GAME_LABELS } from "../../shared/game-labels";
import { DataDirForm } from "./DataDirForm";
import { ExportSection } from "./ExportSection";
import type { JSX } from "react";
import { WarningList } from "../WarningList";
import { errorMessage } from "../../backend/ipc";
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
  /** Grows each time a new, imported, or loaded build replaces the active build. */
  readonly buildGeneration: number;
  readonly error: string;
  readonly notice: string;
  readonly exported: ExportedBuild | undefined;
  readonly files: ImportFiles;
  readonly onExport: () => Promise<boolean>;
  readonly onImport: (input: string) => void;
  readonly onLoadData: (game: Game, dir: string) => Promise<void>;
}

interface ImportFileActions {
  /** Message of the last failed file dialog. Empty when none failed. */
  readonly pickError: string;
  /** Hides the dialog error, so it does not stay next to the result of a later action. */
  readonly clearPickError: () => void;
  /** Opens a native dialog. A failure shows an error and resolves to `undefined`. */
  readonly pickPath: (request: PickRequest) => Promise<string | undefined>;
  readonly handleOpenXmlFile: () => Promise<void>;
  readonly handleSaveXmlFile: () => Promise<void>;
}

/**
 * The file dialog actions of the Import tab. Dialog failures show an error banner until the next
 * action of the tab, or until `buildKey` changes: a top-bar action replaced the build or game.
 */
function useImportFiles(files: ImportFiles, buildKey: string): ImportFileActions {
  const [pickError, setPickError] = useState("");
  const [errorBuildKey, setErrorBuildKey] = useState(buildKey);
  if (errorBuildKey !== buildKey) {
    setErrorBuildKey(buildKey);
    setPickError("");
  }

  async function pickPath(request: PickRequest): Promise<string | undefined> {
    setPickError("");
    try {
      return await files.onPickPath(request);
    } catch (error_) {
      setPickError(`The file dialog failed: ${errorMessage(error_)}`);
      return undefined;
    }
  }

  async function handleOpenXmlFile(): Promise<void> {
    const path = await pickPath({ kind: "open-xml", title: "Open build XML file" });
    if (path !== undefined) {
      files.onImportFile(path);
    }
  }

  async function handleSaveXmlFile(): Promise<void> {
    const path = await pickPath({ kind: "save-xml", title: "Save build XML file" });
    if (path !== undefined) {
      await files.onExportFile(path);
    }
  }
  function clearPickError(): void {
    setPickError("");
  }
  return { clearPickError, handleOpenXmlFile, handleSaveXmlFile, pickError, pickPath };
}

/** Build import and game data loading. */
function ImportTab({
  status,
  build,
  buildGeneration,
  error,
  notice,
  exported,
  files,
  onExport,
  onImport,
  onLoadData,
}: ImportTabProps): JSX.Element {
  const [input, setInput] = useState("");
  const { clearPickError, pickError, pickPath, handleOpenXmlFile, handleSaveXmlFile } =
    useImportFiles(files, `${buildGeneration}:${status?.active_game ?? ""}`);

  return (
    <section aria-label="Import/Export" className="tab-panel">
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      {pickError !== "" && (
        <p role="alert" className="banner error">
          {pickError}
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
          clearPickError();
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
        onExport={async () => {
          clearPickError();
          return onExport();
        }}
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
            pickPath({
              kind: "directory",
              title: `Select ${GAME_LABELS[game]} data directory`,
            })
          }
          onLoadData={async (dataGame, dir) => {
            clearPickError();
            await onLoadData(dataGame, dir);
          }}
        />
      ))}
    </section>
  );
}

export { ImportTab };
