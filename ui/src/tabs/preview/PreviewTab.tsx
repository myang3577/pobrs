import "./preview.css";
import type { JSX } from "react";
import { PreviewHeader } from "./PreviewHeader";
import { PreviewLoadout } from "./loadout/PreviewLoadout";
import { PreviewShareCode } from "./share/PreviewShareCode";
import { PreviewStats } from "./PreviewStats";
import { PreviewTreeNotes } from "./sections/PreviewTreeNotes";
import type { Workbench } from "../../state/use-workbench";
import { buildPreviewHeader } from "./preview-header";
import { buildPreviewStatGroups } from "./preview-stats";
import { usePreviewShareCode } from "./share/use-preview-share-code";

interface PreviewTabProps {
  readonly build: Workbench["build"];
  readonly workbench: Workbench;
}

/** Read-only at-a-glance summary of the active build, modeled after pobb.in. */
function PreviewTab({ build, workbench }: PreviewTabProps): JSX.Element {
  const { loading, shareCode } = usePreviewShareCode(
    build,
    workbench.buildRevision,
    workbench.edits,
  );
  if (build === undefined) {
    return (
      <section aria-label="Preview" className="tab-panel preview-tab">
        <p className="muted">Import a build to preview it.</p>
      </section>
    );
  }
  const header = buildPreviewHeader(build, workbench.status?.active_build?.target_version);
  const groups = buildPreviewStatGroups(build);
  return (
    <section aria-label="Preview" className="tab-panel preview-tab">
      <div className="preview-top">
        <div className="preview-overview">
          <PreviewHeader header={header} />
          <PreviewStats evaluated={build.evaluated} groups={groups} />
        </div>
        <PreviewShareCode loading={loading} shareCode={shareCode} />
      </div>
      <PreviewLoadout build={build} />
      <PreviewTreeNotes build={build} workbench={workbench} />
    </section>
  );
}

export { PreviewTab };
