import type { BuildTreeWorkbench } from "../../../workspace/BuildTree";
import type { BuildView } from "../../../backend/types";
import type { JSX } from "react";
import { PreviewNotes } from "./PreviewNotes";
import { PreviewTree } from "./PreviewTree";

interface PreviewTreeNotesProps {
  readonly build: BuildView;
  readonly workbench: BuildTreeWorkbench;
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
