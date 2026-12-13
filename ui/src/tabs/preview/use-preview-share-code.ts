import { useEffect, useState } from "react";
import type { BuildView } from "../../backend/types";
import type { Workbench } from "../../state/use-workbench";

interface PreviewShareCodeState {
  readonly loading: boolean;
  readonly shareCode: string;
}

interface FetchedShareCode {
  readonly build: BuildView;
  readonly shareCode: string;
}

function resolveState(
  build: BuildView | undefined,
  existing: string | undefined,
  fetched: FetchedShareCode | undefined,
): PreviewShareCodeState {
  if (build === undefined) {
    return { loading: false, shareCode: "" };
  }
  if (existing !== undefined) {
    return { loading: false, shareCode: existing };
  }
  if (fetched?.build === build) {
    return { loading: false, shareCode: fetched.shareCode };
  }
  return { loading: true, shareCode: "" };
}

/**
 * Loads the active build's share code using the same export path as the Export modal, reusing
 * `edits.exported` when the current build has already been exported.
 */
function usePreviewShareCode(
  build: BuildView | undefined,
  edits: Pick<Workbench["edits"], "exportBuild" | "exported">,
): PreviewShareCodeState {
  const { exportBuild, exported } = edits;
  const [fetched, setFetched] = useState<FetchedShareCode>();
  const existing = exported?.share_code;

  useEffect(() => {
    let current = true;
    async function load(target: BuildView): Promise<void> {
      const result = await exportBuild();
      if (current) {
        setFetched({ build: target, shareCode: result?.share_code ?? "" });
      }
    }
    if (build !== undefined && existing === undefined) {
      void load(build);
    }
    return (): void => {
      current = false;
    };
  }, [build, existing, exportBuild]);

  return resolveState(build, existing, fetched);
}

export { usePreviewShareCode };
