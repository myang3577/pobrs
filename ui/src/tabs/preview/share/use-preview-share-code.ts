import { useEffect, useState } from "react";
import type { BuildView } from "../../../backend/types";
import type { Workbench } from "../../../state/use-workbench";

interface PreviewShareCodeState {
  readonly loading: boolean;
  readonly shareCode: string;
}

interface FailedExport {
  readonly build: BuildView;
  readonly revision: number;
}

/** Loads the current share code without changing the workbench banners. */
function usePreviewShareCode(
  build: BuildView | undefined,
  revision: number,
  edits: Pick<Workbench["edits"], "exportBuildQuietly" | "exported">,
): PreviewShareCodeState {
  const { exportBuildQuietly, exported } = edits;
  const [failed, setFailed] = useState<FailedExport>();

  useEffect(() => {
    let current = true;
    async function load(target: BuildView): Promise<void> {
      if (!(await exportBuildQuietly()) && current) {
        setFailed({ build: target, revision });
      }
    }
    if (build !== undefined && exported === undefined) {
      void load(build);
    }
    return (): void => {
      current = false;
    };
  }, [build, revision, exported, exportBuildQuietly]);

  const exportFailed = failed?.build === build && failed?.revision === revision;
  return {
    loading: build !== undefined && exported === undefined && !exportFailed,
    shareCode: exported?.share_code ?? "",
  };
}

export { usePreviewShareCode };
