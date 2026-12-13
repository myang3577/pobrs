// The props of each view of the Compare tab.

import type { BuildDiff, BuildView, ComparedEdit } from "../../backend/types";
import type { Workbench } from "../../state/use-workbench";

/** What each view of the Compare tab shows and changes. */
interface CompareViewProps {
  /** The active build, the left side. */
  readonly primary: BuildView;
  /** The shown compared build, the right side. */
  readonly compared: BuildView;
  /** What the compared build changes relative to the active build, without stats. */
  readonly diff: BuildDiff;
  /** 0-based position of the compared build. */
  readonly index: number;
  /** Name of the active build. */
  readonly primaryLabel: string;
  /** Name of the compared build. */
  readonly comparedLabel: string;
  /** The queries and the edits of the active build. */
  readonly workbench: Workbench;
  /** Edits the compared build. */
  readonly onEditCompared: (edit: ComparedEdit) => Promise<boolean>;
}

export type { CompareViewProps };
