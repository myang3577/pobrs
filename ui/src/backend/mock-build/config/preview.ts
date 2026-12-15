import type { BuildView, StatDelta, StatMap, TreeGraphView } from "../../types";
import { deltasBetween, recalculate } from "../../mock-stats";
import type { ConfigScalar } from "../../types/config";
import { configValue } from "../../../tabs/config/catalog/options";
import { setConfig } from "./index";

interface PreviewContext {
  readonly build: BuildView;
  readonly baseStats: StatMap;
  readonly tree: TreeGraphView;
}

/** The stat change of setting a mock checkbox or list, whose id is its name. */
function previewMockConfigValue(
  ctx: PreviewContext,
  id: string,
  value: ConfigScalar,
): readonly StatDelta[] {
  const after = recalculate(setConfig(ctx.build, id, configValue(value)), ctx.baseStats, ctx.tree);
  return deltasBetween(ctx.build, after);
}

export { previewMockConfigValue };
