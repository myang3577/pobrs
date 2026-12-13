import type { BuildView } from "../../../backend/types";
import type { JSX } from "react";
import { PreviewNotes } from "./PreviewNotes";
import { PreviewTree } from "./PreviewTree";
import type { ReadOnlyTreeWorkbench } from "../../../workspace/ReadOnlyTree";

interface PreviewTreeNotesProps {
  readonly build: BuildView;
  readonly workbench: ReadOnlyTreeWorkbench;
}

/** Passive tree and notes sections of the Preview tab. */
function PreviewTreeNotes({ build, workbench }: PreviewTreeNotesProps): JSX.Element {
  return (
    <>
      <PreviewTree build={build} workbench={workbench} />
      <PreviewNotes notes={build.notes} />
    </>
  );
}

export { PreviewTreeNotes };
