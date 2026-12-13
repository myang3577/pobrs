import type { BuildView } from "../../../backend/types";
import type { JSX } from "react";
import { ReadOnlyTree } from "../../../workspace/ReadOnlyTree";
import type { Workbench } from "../../../state/use-workbench";

interface ComparedTreeProps {
  readonly build: BuildView;
  readonly workbench: Workbench;
}

/** The tree of the compared build, to the right of the tree of the active build. */
function ComparedTree({ build, workbench }: ComparedTreeProps): JSX.Element {
  return <ReadOnlyTree build={build} workbench={workbench} />;
}

export { ComparedTree };
