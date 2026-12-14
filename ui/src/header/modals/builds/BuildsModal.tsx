// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { joinPath, nameOf } from "./list-rules";
import { ActionPanel } from "./forms/ActionPanel";
import { BuildList } from "./list/BuildList";
import type { BuildXmlFiles } from "./forms/XmlFileButtons";
import type { BuildsDialogContext } from "./use-builds-dialog";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { ListToolbar } from "./ListToolbar";
import { Modal } from "../Modal";
import { SaveForm } from "./forms/SaveForm";
import { XmlFileButtons } from "./forms/XmlFileButtons";
import { useBuildsDialog } from "./use-builds-dialog";

interface BuildsModalProps extends BuildsDialogContext {
  /** The active game, whose classes the search example names. */
  readonly game: Game;
  /** Whether a build exists to save. */
  readonly canSave: boolean;
  /** Build XML files. Absent where the dialog saves the build before another action. */
  readonly xmlFiles?: BuildXmlFiles | undefined;
}

/**
 * The saved build list of upstream `BuildList.lua`: New, New Folder, the actions on the selected
 * row, the sort, the search, the folder path, and the list. Below them, the save of the active
 * build by name and the build XML files.
 */
function BuildsModal(props: BuildsModalProps): JSX.Element {
  const { game, canSave, activeBuildName, onClose, xmlFiles } = props;
  const { saved, query, changeQuery, rows, folders, selection, moves, startNewBuild, save } =
    useBuildsDialog(props);
  const { busy, error } = saved;
  const { pending, handlers, pendingHandlers } = selection;
  return (
    <Modal title="Saved builds" onClose={onClose}>
      <ListToolbar
        game={game}
        query={query}
        busy={busy}
        selected={rows.find((row) => selection.isSelected(row))}
        handlers={handlers}
        onChange={changeQuery}
        onNewBuild={startNewBuild}
        onNewFolder={() => {
          pendingHandlers.onNewFolder();
        }}
      />
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      {pending !== undefined && (
        <ActionPanel
          pending={pending}
          folder={query.folder}
          folders={folders}
          busy={busy}
          handlers={pendingHandlers}
        />
      )}
      <BuildList
        rows={rows}
        folder={query.folder}
        isSelected={selection.isSelected}
        waiting={pending !== undefined}
        handlers={handlers}
        moves={moves}
        onOpenFolder={(folder) => {
          selection.clearSelection();
          changeQuery({ folder });
        }}
      />
      <SaveForm
        initialName={nameOf(activeBuildName ?? "")}
        isSaveAs={(name) =>
          activeBuildName !== null &&
          name !== "" &&
          joinPath(query.folder, name) !== activeBuildName
        }
        disabled={busy || !canSave}
        onSave={save}
      />
      {xmlFiles !== undefined && (
        <XmlFileButtons
          files={xmlFiles}
          canSave={canSave}
          busy={busy}
          showError={saved.showError}
          onClose={onClose}
        />
      )}
    </Modal>
  );
}

export { BuildsModal };
