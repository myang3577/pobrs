// The stat changes of a skill group or gem edit, for the stat comparisons of the Skills tab
// Tooltips (upstream `AddStatComparesToTooltip`), and the level of a gem that a gem slot chooses.

import type { SkillEditPreview, StatDelta } from "../../../backend/types";
import { createContext, useContext, useEffect, useEffectEvent, useState } from "react";

type PreviewSkillEdit = (edit: SkillEditPreview) => Promise<readonly StatDelta[]>;
type LoadChosenGemLevel = (gemId: string) => Promise<number>;

/** The preview commands and the build revision that they compute against. */
interface SkillEditPreviewSource {
  readonly load: PreviewSkillEdit | undefined;
  /** The level that a gem takes when a gem slot chooses it (`ProcessGemLevel`). */
  readonly loadGemLevel: LoadChosenGemLevel | undefined;
  readonly revision: number;
}

/** Without a provider, no tooltip compares stats or shows the gem of a choice. */
const NO_PREVIEW: SkillEditPreviewSource = {
  load: undefined,
  loadGemLevel: undefined,
  revision: Number.NaN,
};

const SkillEditPreviewContext = createContext<SkillEditPreviewSource>(NO_PREVIEW);

interface Loaded<Value> {
  readonly key: string;
  readonly value: Value;
}

/**
 * The value of `query` for `key`, once it loads. A new key loads it again, so the value of an
 * older build does not show. `query` must not reject.
 */
function useKeyedQuery<Value>(
  key: string,
  query: (() => Promise<Value>) | undefined,
): Value | undefined {
  const [loaded, setLoaded] = useState<Loaded<Value>>();
  const currentQuery = useEffectEvent(() => query);
  useEffect(() => {
    let live = true;
    async function fetchValue(load: () => Promise<Value>): Promise<void> {
      const value = await load();
      if (live) {
        setLoaded({ key, value });
      }
    }
    const load = currentQuery();
    if (load !== undefined) {
      void fetchValue(load);
    }
    return (): void => {
      live = false;
    };
  }, [key]);
  if (loaded?.key !== key) {
    return undefined;
  }
  return loaded.value;
}

/** The edit of `kind`. `gemId` is the gem of a gem choice. */
function editOf(
  kind: SkillEditPreview["kind"],
  [groupIndex, gemIndex]: readonly [number, number],
  gemId: string,
): SkillEditPreview {
  if (kind === "toggle_group") {
    return { group_index: groupIndex, kind };
  }
  if (kind === "choose_gem") {
    return { gem_id: gemId, gem_index: gemIndex, group_index: groupIndex, kind };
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

/** The level, or none when the gem is unknown. */
async function levelOrNone(source: LoadChosenGemLevel, gemId: string): Promise<number | undefined> {
  try {
    return await source(gemId);
  } catch {
    // Without a level, the tooltip does not show the gem.
    return undefined;
  }
}

/**
 * The stat changes of an edit, once they load. A failed preview has no changes. A new build
 * revision loads them again, so the changes of an older build do not show. `gemId` is the gem of
 * a gem choice.
 */
function useSkillEditPreview(
  kind: SkillEditPreview["kind"],
  [groupIndex, gemIndex]: readonly [number, number],
  gemId = "",
): readonly StatDelta[] | undefined {
  const { load, revision } = useContext(SkillEditPreviewContext);
  const key = `${revision}:${kind}:${groupIndex}:${gemIndex}:${gemId}`;
  return useKeyedQuery(
    key,
    load && (async () => deltasOrNone(load, editOf(kind, [groupIndex, gemIndex], gemId))),
  );
}

/**
 * The level that gem `gemId` takes when a gem slot chooses it, once it loads: the level of the
 * Gem Options for the gem and the character level. A new build revision loads it again.
 */
function useChosenGemLevel(gemId: string): number | undefined {
  const { loadGemLevel, revision } = useContext(SkillEditPreviewContext);
  return useKeyedQuery(
    `${revision}:${gemId}`,
    loadGemLevel && (async () => levelOrNone(loadGemLevel, gemId)),
  );
}

export { SkillEditPreviewContext, useChosenGemLevel, useSkillEditPreview };
export type { LoadChosenGemLevel, PreviewSkillEdit };
