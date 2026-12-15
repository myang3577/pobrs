// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { folderOf, hasSeparator, joinPath, nameOf } from "./builds/list-rules";
import type { FolderSortMode } from "./SaveAsFolderBrowser";
import type { JSX } from "react";
import { Modal } from "./Modal";
import { NameHint } from "./builds/forms/NameHint";
import { SaveAsFolderBrowser } from "./SaveAsFolderBrowser";
import type { SavedBuildList } from "../../backend/types";
import type { SavedBuilds } from "../../state/saved-builds/use-saved-builds";
import { useSavedList } from "./builds/use-saved-list";
import { useState } from "react";

interface SaveAsModalProps {
  readonly savedBuilds: SavedBuilds;
  /** Path of the active saved build, or `null` when unnamed. */
  readonly activeBuildName: string | null;
  readonly onClose: () => void;
}

function buildExists(list: SavedBuildList, targetPath: string): boolean {
  const lower = targetPath.toLowerCase();
  return list.builds.some((entry) => entry.path.toLowerCase() === lower);
}

function modalTitle(activeBuildName: string | null): string {
  if (activeBuildName === null) {
    return "Save";
  }
  return "Save As";
}

/** Validation state for the candidate save path. */
function targetState(
  list: SavedBuildList,
  folder: string,
  name: string,
): {
  readonly duplicate: boolean;
  readonly invalid: boolean;
  readonly separated: boolean;
  readonly targetPath: string;
} {
  const trimmed = name.trim();
  const separated = hasSeparator(trimmed);
  const targetPath = joinPath(folder, trimmed);
  const duplicate = trimmed !== "" && !separated && buildExists(list, targetPath);
  return { duplicate, invalid: trimmed === "" || separated || duplicate, separated, targetPath };
}

/** Upstream `Build:OpenSaveAsPopup`: saves the active build under a new name and folder. */
function SaveAsModal({ savedBuilds, activeBuildName, onClose }: SaveAsModalProps): JSX.Element {
  const { list, loaded, banner, busy, change } = useSavedList(savedBuilds.list);
  const [name, setName] = useState(nameOf(activeBuildName ?? ""));
  const [folder, setFolder] = useState(folderOf(activeBuildName ?? ""));
  const [sort, setSort] = useState<FolderSortMode>("name");
  const target = targetState(list, folder, name);

  async function save(): Promise<void> {
    if (!loaded || target.invalid) {
      return;
    }
    if (await change(async () => savedBuilds.save(target.targetPath))) {
      onClose();
    }
  }

  async function createFolder(folderName: string): Promise<boolean> {
    const nextPath = joinPath(folder, folderName);
    const created = await change(async () => savedBuilds.createFolder(nextPath));
    if (created) {
      setFolder(nextPath);
    }
    return created;
  }

  return (
    <Modal title={modalTitle(activeBuildName)} onClose={onClose}>
      <form
        className="save-as-form"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <label className="save-as-name">
          Enter new build name:
          <input
            type="text"
            value={name}
            onChange={(event) => {
              setName(event.target.value);
            }}
          />
        </label>
        {target.separated && <NameHint />}
        {target.duplicate && (
          <p className="muted">A build with that name already exists in this folder.</p>
        )}
        {banner !== undefined && (
          <p role="alert" className="banner error">
            {banner.message}
          </p>
        )}
        <SaveAsFolderBrowser
          list={list}
          folder={folder}
          sort={sort}
          busy={busy}
          onSortChange={setSort}
          onOpenFolder={setFolder}
          onCreateFolder={createFolder}
        />
        <div className="modal-actions">
          <button type="submit" disabled={busy || !loaded || target.invalid}>
            Save
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </form>
    </Modal>
  );
}

export { SaveAsModal };
