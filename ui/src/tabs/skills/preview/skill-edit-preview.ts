// The stat changes of a skill group or gem edit, for the stat comparisons of the Skills tab
// Tooltips (upstream `AddStatComparesToTooltip`).

import type { SkillEditPreview, StatDelta } from "../../../backend/types";
import { createContext, useContext, useEffect, useState } from "react";

type PreviewSkillEdit = (edit: SkillEditPreview) => Promise<readonly StatDelta[]>;

/** The preview command and the build revision that it computes against. */
interface SkillEditPreviewSource {
  readonly load: PreviewSkillEdit | undefined;
  readonly revision: number;
}

/** Without a provider, no tooltip compares stats. */
const NO_PREVIEW: SkillEditPreviewSource = { load: undefined, revision: Number.NaN };

const SkillEditPreviewContext = createContext<SkillEditPreviewSource>(NO_PREVIEW);

interface Loaded {
  readonly key: string;
  readonly deltas: readonly StatDelta[];
}

function editOf(
  kind: SkillEditPreview["kind"],
  groupIndex: number,
  gemIndex: number,
): SkillEditPreview {
  if (kind === "toggle_group") {
    return { group_index: groupIndex, kind };
  }
  return { gem_index: gemIndex, group_index: groupIndex, kind };
}

/** The stat changes, or none when the preview fails. */
async function deltasOrNone(
  source: PreviewSkillEdit,
  edit: SkillEditPreview,
): Promise<readonly StatDelta[]> {
  try {
    return await source(edit);
  } catch {
    // Without a calculation, the tooltip shows no stat changes.
    return [];
  }
}

/**
 * The stat changes of an edit, once they load. A failed preview has no changes. A new build
 * revision loads them again, so the changes of an older build do not show.
 */
function useSkillEditPreview(
  kind: SkillEditPreview["kind"],
  groupIndex: number,
  gemIndex: number,
): readonly StatDelta[] | undefined {
  const { load, revision } = useContext(SkillEditPreviewContext);
  const key = `${revision}:${kind}:${groupIndex}:${gemIndex}`;
  const [loaded, setLoaded] = useState<Loaded>();
  useEffect(() => {
    let live = true;
    async function fetchDeltas(source: PreviewSkillEdit): Promise<void> {
      const deltas = await deltasOrNone(source, editOf(kind, groupIndex, gemIndex));
      if (live) {
        setLoaded({ deltas, key });
      }
    }
    if (load !== undefined) {
      void fetchDeltas(load);
    }
    return (): void => {
      live = false;
    };
  }, [gemIndex, groupIndex, key, kind, load]);
  if (loaded?.key !== key) {
    return undefined;
  }
  return loaded.deltas;
}

export { SkillEditPreviewContext, useSkillEditPreview };
export type { PreviewSkillEdit };
