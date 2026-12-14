// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";
import type { ListMoves } from "../moves/use-list-moves";
import { joinPath } from "../list-rules";

interface FolderPathProps {
  /** The open folder. Empty for the builds directory. */
  readonly folder: string;
  readonly onOpenFolder: (path: string) => void;
  /** The drop of a dragged entry on a folder of the path. */
  readonly folderDropProps: ListMoves["folderDropProps"];
}

interface PathPart {
  readonly name: string;
  readonly path: string;
}

/**
 * Name of the builds directory, as upstream `PathControl` names its base folder after the last
 * part of the builds path.
 */
const BUILDS_FOLDER_NAME = "Builds";

/** The folders from the builds directory to `folder`. */
function pathParts(folder: string): readonly PathPart[] {
  const parts: PathPart[] = [{ name: BUILDS_FOLDER_NAME, path: "" }];
  for (const name of folder.split("/").filter(Boolean)) {
    parts.push({ name, path: joinPath(parts.at(-1)?.path ?? "", name) });
  }
  return parts;
}

/**
 * The folders from the builds directory to the open folder, as the buttons of upstream
 * `PathControl`.
 */
function FolderPath({ folder, onOpenFolder, folderDropProps }: FolderPathProps): JSX.Element {
  return (
    <nav aria-label="Folder path" className="builds-path">
      {pathParts(folder).map(({ name, path }) => (
        <button
          key={path}
          type="button"
          aria-current={path === folder}
          {...folderDropProps(path)}
          onClick={() => {
            onOpenFolder(path);
          }}
        >
          {name}
        </button>
      ))}
    </nav>
  );
}

export { BUILDS_FOLDER_NAME, FolderPath };
