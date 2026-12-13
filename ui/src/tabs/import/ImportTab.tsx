// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AppStatus,
  BuildView,
  ExportedBuild,
  Game,
  PartyEdit,
  PickRequest,
} from "../../backend/types";
import type { ComponentProps, JSX } from "react";
import { GAMES, GAME_LABELS } from "../../shared/game-labels";
import { BuildInputForm } from "./BuildInputForm";
import type { BuildInputFormProps } from "./BuildInputForm";
import type { BuildPlannerCommands } from "../../backend/types/build-files";
import { BuildPlannerSection } from "./planner/BuildPlannerSection";
import { DataDirForm } from "./DataDirForm";
import { ExportSection } from "./ExportSection";
import { WarningList } from "../../shared/WarningList";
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
  readonly links: BuildInputFormProps["links"];
  /** Commands of the build planner files of `PoE` 2. */
  readonly buildPlanner: BuildPlannerCommands;
  /** Where the build planner controls stay when the workspace unmounts the tab. */
  readonly plannerDraft: ComponentProps<typeof BuildPlannerSection>["draftSlot"];
  readonly onSetPlannerGeneratedItemText: (on: boolean) => Promise<boolean>;
  readonly onExport: () => Promise<boolean>;
  /** Edits the Party settings, such as "Export Support". */
  readonly onEditParty: (edit: PartyEdit) => Promise<boolean>;
  readonly onImport: BuildInputFormProps["onImport"];
  readonly onCompare: BuildInputFormProps["onCompare"];
  readonly onLoadData: (game: Game, dir: string) => Promise<void>;
  /** Whether the import box takes the focus. */
  readonly focusImport: boolean;
  readonly onImportFocused: () => void;
}

interface ImportFileActions {
  /** Message of the last failed file dialog or link. Empty when none failed. */
  readonly pickError: string;
  readonly setPickError: (message: string) => void;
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
  return {
    clearPickError,
    handleOpenXmlFile,
    handleSaveXmlFile,
    pickError,
    pickPath,
    setPickError,
  };
}

/** The banners of the errors that are not empty, then of the notice. */
function banners(errors: readonly string[], notice: string): JSX.Element {
  return (
    <>
      {errors
        .filter((text) => text !== "")
        .map((text) => (
          <p key={text} role="alert" className="banner error">
            {text}
          </p>
        ))}
      {notice !== "" && (
        <p role="status" className="banner info">
          {notice}
        </p>
      )}
    </>
  );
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
  links,
  buildPlanner,
  plannerDraft,
  onSetPlannerGeneratedItemText,
  onExport,
  onEditParty,
  onImport,
  onCompare,
  onLoadData,
  focusImport,
  onImportFocused,
}: ImportTabProps): JSX.Element {
  const {
    clearPickError,
    pickError,
    pickPath,
    handleOpenXmlFile,
    handleSaveXmlFile,
    setPickError,
  } = useImportFiles(files, `${buildGeneration}:${status?.active_game ?? ""}`);

  return (
    <section aria-label="Import/Export" className="tab-panel">
      {banners([error, pickError], notice)}
      <WarningList warnings={build?.warnings ?? []} />
      <h2>Import build</h2>
      <BuildInputForm
        links={links}
        hasSavedFile={typeof build?.active_build_name === "string"}
        onClearError={clearPickError}
        onError={setPickError}
        onImport={onImport}
        onCompare={onCompare}
        onOpenXmlFile={handleOpenXmlFile}
        focus={focusImport}
        onFocused={onImportFocused}
      />
      <ExportSection
        hasBuild={build !== undefined}
        exported={exported}
        exportSupport={build?.export_party ?? false}
        onExportSupport={(value) => {
          void onEditParty({ type: "exportSupport", value });
        }}
        onExport={async () => {
          clearPickError();
          return onExport();
        }}
        onSaveXmlFile={handleSaveXmlFile}
      />
      {build?.game === "poe2" && (
        <BuildPlannerSection
          key={buildGeneration}
          build={build}
          commands={buildPlanner}
          draftSlot={plannerDraft}
          draftScope={String(buildGeneration)}
          onSetGeneratedItemText={onSetPlannerGeneratedItemText}
        />
      )}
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
export type { ImportTabProps };
