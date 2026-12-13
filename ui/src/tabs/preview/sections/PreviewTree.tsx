import { buildPreviewPassives, hasAllocatedTree } from "./preview-passives";
import type { BuildView } from "../../../backend/types";
import type { JSX } from "react";
import { PreviewPassiveLists } from "./PreviewPassiveLists";
import { ReadOnlyTree } from "../../../workspace/ReadOnlyTree";
import type { ReadOnlyTreeWorkbench } from "../../../workspace/ReadOnlyTree";
import { useMemo } from "react";

interface PreviewTreeProps {
  readonly build: BuildView;
  readonly workbench: ReadOnlyTreeWorkbench;
}

/** Read-only passive tree and allocated keystone/notable lists of the active tree spec. */
function PreviewTree({ build, workbench }: PreviewTreeProps): JSX.Element | undefined {
  const lists = useMemo(() => buildPreviewPassives(build, workbench.tree), [build, workbench.tree]);
  if (!hasAllocatedTree(build)) {
    return undefined;
  }
  return (
    <section aria-label="Passive Tree" className="preview-section preview-tree">
      <h2 className="preview-section-title">Passive Tree</h2>
      <PreviewPassiveLists lists={lists} />
      <div className="preview-tree-frame">
        <ReadOnlyTree build={build} workbench={workbench} />
      </div>
    </section>
  );
}

export { PreviewTree };
