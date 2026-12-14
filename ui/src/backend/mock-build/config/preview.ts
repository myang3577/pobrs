import type { BuildView, StatDelta, StatMap, TreeGraphView } from "../../types";
import { deltasBetween, recalculate } from "../../mock-stats";
import { setConfig, setCustomModBlocks } from "./index";
import type { ConfigScalar } from "../../types/config";
import { configValue } from "../../../tabs/config/catalog/options";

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

/** The stat change of toggling a mock custom modifier block at `index` to `enabled`. */
function previewMockCustomModBlock(
  ctx: PreviewContext,
  index: number,
  enabled: boolean,
): readonly StatDelta[] {
  const current = ctx.build.custom_mod_blocks[index];
  if (current === undefined || current.enabled === enabled || current.text.trim() === "") {
    return [];
  }
  const blocks = ctx.build.custom_mod_blocks.map((block, blockIndex) => {
    if (blockIndex === index) {
      return { enabled, text: block.text, title: block.title };
    }
    return block;
  });
  const after = recalculate(setCustomModBlocks(ctx.build, blocks), ctx.baseStats, ctx.tree);
  return deltasBetween(ctx.build, after);
}

export { previewMockConfigValue, previewMockCustomModBlock };
