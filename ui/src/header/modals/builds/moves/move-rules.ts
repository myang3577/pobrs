// Where a cut, copied, or dragged entry of the saved build list goes, as upstream
// `BuildListHelpers.CanMoveToSubPath` and `listMode:GetDestName` decide.

import { folderOf, joinPath, nameOf } from "../list-rules";
import type { ListRow } from "../list-rules";
import type { SavedBuildList } from "../../../../backend/types";

/** The number of the first name that upstream adds to a taken build name. */
const FIRST_COPY_NUMBER = 2;
const NUMBER_STEP = 1;

type Entry = Pick<ListRow, "kind" | "path">;

/** Whether an entry can go to `folder`: another folder, and for a folder not into itself. */
function canMoveTo(entry: Entry, folder: string): boolean {
  if (folderOf(entry.path) === folder) {
    return false;
  }
  return entry.kind === "build" || !`${folder}/`.startsWith(`${entry.path}/`);
}

/**
 * The path of an entry in `folder`. A build whose name is taken there gets `[2]`, `[3]`, and so
 * on after its name.
 */
function destinationPath(list: SavedBuildList, entry: Entry, folder: string): string {
  const name = nameOf(entry.path);
  const path = joinPath(folder, name);
  if (entry.kind === "folder") {
    return path;
  }
  const taken = new Set(list.builds.map((build) => build.path));
  let candidate = path;
  for (let number = FIRST_COPY_NUMBER; taken.has(candidate); number += NUMBER_STEP) {
    candidate = joinPath(folder, `${name}[${number}]`);
  }
  return candidate;
}

export { canMoveTo, destinationPath };
