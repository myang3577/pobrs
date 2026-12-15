// Mock queries of the Compare tab: the power report stand-in, the Calcs of a compared build, the
// Gem states of its groups, and the preview of "Equip".

// Fixtures mirror the JSON of the Rust commands, with null. Small numbers read clearer as literals.
/* oxlint-disable unicorn/no-null, eslint/no-magic-numbers, eslint/no-ternary */
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import type {
  BuildView,
  CompareCommands,
  ComparePowerRow,
  ComparedItemPlace,
  Game,
} from "../types";
import { createSkillMockCommands } from "../mock-build/skill-commands";
import { mockGemStates } from "../mock-build/gems/options";

interface QueryContext {
  readonly loaded: ReadonlySet<Game>;
  /** The active build. */
  readonly requireBuild: () => BuildView;
}

type CompareQueries = Pick<
  CompareCommands,
  | "compareCalcsDifferences"
  | "comparePowerReport"
  | "comparedGroupGemStates"
  | "inspectComparedCalcs"
  | "previewComparedItem"
>;

function percentOf(impact: number, before: number): number {
  if (before === 0) {
    return 0;
  }
  return (impact / Math.abs(before)) * 100;
}

/** A stand-in for the power report: the stat change spread over the compared nodes. */
function mockPowerRows(primary: BuildView, compared: BuildView, stat: string): ComparePowerRow[] {
  const added = compared.allocated_nodes.filter((node) => !primary.allocated_nodes.includes(node));
  const before = primary.stats[stat] ?? 0;
  const change = (compared.stats[stat] ?? 0) - before;
  if (added.length === 0 || change === 0) {
    return [];
  }
  const impact = change / added.length;
  return added.map((node) => ({
    category: "tree",
    impact,
    item_id: null,
    name: `Node ${node}`,
    node_id: node,
    per_point: impact,
    percent: percentOf(impact, before),
    points: 1,
    rarity: null,
  }));
}

/** The raw text of the item of `compared` at `place`. */
function itemText(compared: BuildView, place: ComparedItemPlace): string {
  const socket =
    "socket" in place
      ? compared.jewel_sockets.find((entry) => entry.node_id === place.socket)
      : undefined;
  const raw =
    "slot" in place
      ? compared.items.find((item) => item.slot === place.slot)?.raw
      : compared.jewel_items.find((jewel) => jewel.id === socket?.item_id)?.raw;
  if (raw === undefined) {
    throw new Error("not found: item of the compared build");
  }
  return raw;
}

/** The queries of the compared builds. `entryAt` finds the compared build at an index. */
function createCompareQueries(
  context: QueryContext,
  entryAt: (index: number) => { readonly build: BuildView },
): CompareQueries {
  return {
    // The mock builds have no modifier breakdowns that differ.
    compareCalcsDifferences: async (index) => {
      entryAt(index);
      return [];
    },
    comparePowerReport: async (index, stat, categories) => ({
      rows: categories.tree
        ? mockPowerRows(context.requireBuild(), entryAt(index).build, stat)
        : [],
      stat,
    }),
    comparedGroupGemStates: async (index, groupIndex) =>
      mockGemStates(entryAt(index).build, groupIndex),
    inspectComparedCalcs: async (index, target, cell) => {
      const { build } = entryAt(index);
      const { loaded } = context;
      const commands = createSkillMockCommands(() => build, { build: () => build, loaded });
      return commands.inspectCalcs(target, cell);
    },
    // The mock calculation has no stat changes for an equip preview.
    previewComparedItem: async (index, place) => {
      itemText(entryAt(index).build, place);
      return { deltas: [], slot: "slot" in place ? place.slot : `Jewel ${place.socket}` };
    },
  };
}

export { createCompareQueries, itemText };
