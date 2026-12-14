import type { BuildView, StatDelta, StatMap, TreeGraphView } from "../../types";
import { deltasBetween, recalculate } from "../../mock-stats";
import { setConfig } from "./index";

interface PreviewContext {
  readonly build: BuildView;
  readonly baseStats: StatMap;
  readonly tree: TreeGraphView;
}

/** The stat change of setting a mock checkbox, whose id is its name. */
function previewMockConfigCheck(
  ctx: PreviewContext,
  id: string,
  value: boolean,
): readonly StatDelta[] {
  const after = recalculate(
    setConfig(ctx.build, id, { type: "bool", value }),
    ctx.baseStats,
    ctx.tree,
  );
  return deltasBetween(ctx.build, after);
}

export { previewMockConfigCheck };
