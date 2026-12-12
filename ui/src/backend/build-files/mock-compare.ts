// Mock commands of the Compare tab: compared builds from build codes and saved builds, their own
// Edits, the copies to the active build, and a simple stand-in for the power report.

// Fixtures mirror the JSON of the Rust commands, with null. Small numbers read clearer as literals.
/* oxlint-disable unicorn/no-null, eslint/no-magic-numbers, eslint/no-ternary */
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import type {
  BuildView,
  CompareCommands,
  ComparePowerRow,
  ComparedBuilds,
  ComparedEdit,
  ComparedItemPlace,
  ConfigValue,
  Game,
} from "../types";
import { addItem, equipPoolItem, nextItemId } from "../mock-build/item-pool";
import { createSet, createSetMockCommands, diffBuilds } from "../mock-build/sets";
import { removeConfig, setCharacterChoices, setConfig, setTreeJewel } from "../mock-edits";
import type { SetCharacterChoicesInput } from "../types/character";
import { createSkillMockCommands } from "../mock-build/skill-commands";

interface CompareEntry {
  readonly label: string;
  build: BuildView;
}

interface MockCompareContext {
  readonly loaded: ReadonlySet<Game>;
  /** The active build. */
  readonly requireBuild: () => BuildView;
  /** Parses a mock build code or XML and calculates it for a comparison. */
  readonly evaluateInput: (input: string) => BuildView;
  /** Calculates a saved build for a comparison. */
  readonly evaluateSaved: (name: string) => BuildView;
  /** Recalculates `edited`, an edit of `current`. */
  readonly recalculate: (current: BuildView, edited: BuildView) => BuildView;
  /** Applies and records an edit of the active build. */
  readonly edit: (fn: (build: BuildView) => BuildView) => BuildView;
}

interface MockCompare extends CompareCommands {
  /** Removes the compared builds, as a new active build does. */
  readonly clear: () => void;
}

type EntryCommands = ReturnType<typeof createSetMockCommands> &
  ReturnType<typeof createSkillMockCommands>;

function configValue(view: BuildView["config"][number]): ConfigValue {
  if (view.kind === "bool") {
    return { type: "bool", value: view.value === "true" };
  }
  if (view.kind === "number") {
    return { type: "number", value: Number(view.value) };
  }
  return { type: "text", value: view.value };
}

function savedLabel(name: string): string {
  return (name.split("/").at(-1) ?? name).replace(/\.xml$/u, "");
}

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

interface ItemCopy {
  readonly raw: string;
  readonly place: ComparedItemPlace;
  readonly equip: boolean;
}

function copyItem(build: BuildView, { raw, place, equip }: ItemCopy): BuildView {
  const id = nextItemId(build.all_items);
  const added = addItem(build, raw);
  if (!equip) {
    return added;
  }
  if ("slot" in place) {
    return equipPoolItem(added, id, place.slot);
  }
  return setTreeJewel(added, place.socket, id);
}

function copySpec(build: BuildView, compared: BuildView, activate: boolean): BuildView {
  const title = compared.tree_specs.find((spec) => spec.id === compared.active_spec)?.title;
  const created = createSet(build, {
    activate,
    kind: "tree_spec",
    title: `${title ?? "Default"} (Compared)`,
  });
  if (!activate) {
    return created;
  }
  return {
    ...created,
    allocated_nodes: compared.allocated_nodes,
    mastery_effects: compared.mastery_effects,
  };
}

function copyConfig(build: BuildView, compared: BuildView): BuildView {
  let next = build;
  for (const input of compared.config) {
    next = setConfig(next, input.name, configValue(input));
  }
  return next;
}

/** The input of `setCharacterChoices` for an edit of the bandit and the pantheon. */
function characterInput(
  change: Extract<ComparedEdit, { kind: "character_choices" }>,
): SetCharacterChoicesInput {
  return {
    ...(change.bandit !== null && { bandit: change.bandit }),
    ...(change.pantheon_major !== null && { pantheonMajor: change.pantheon_major }),
    ...(change.pantheon_minor !== null && { pantheonMinor: change.pantheon_minor }),
  };
}

/** A config or character edit of a compared build. `undefined` for the edits of other commands. */
function directEdit(change: ComparedEdit): ((build: BuildView) => BuildView) | undefined {
  if (change.kind === "config") {
    return (build) => setConfig(build, change.name, change.value);
  }
  if (change.kind === "remove_config") {
    return (build) => removeConfig(build, change.name);
  }
  if (change.kind === "character_choices") {
    return (build) => setCharacterChoices(build, characterInput(change));
  }
  return undefined;
}

/** Applies an edit of the sets or the skills of a compared build with the mock commands. */
async function applyEdit(commands: EntryCommands, change: ComparedEdit): Promise<void> {
  if (change.kind === "sets") {
    await commands.switchLoadout(change.selection);
  } else if (change.kind === "main_socket_group") {
    await commands.setMainSocketGroup(change.group);
  } else if (change.kind === "main_active_skill") {
    const { active_skill: mainActiveSkill, group_index: groupIndex } = change;
    await commands.updateSkillGroup({ groupIndex, mainActiveSkill });
  } else if (change.kind === "main_skill") {
    await commands.updateMainSkillChoices(change.choices);
  } else if (change.kind === "calcs_skill") {
    const { active_skill: activeSkill, choices, group_index: groupIndex } = change;
    await commands.updateCalcsSkillChoices({
      ...(activeSkill === null ? {} : { activeSkill }),
      choices,
      groupIndex,
    });
  }
}

function createMockCompare(context: MockCompareContext): MockCompare {
  const entries: CompareEntry[] = [];
  let active = 0;

  function view(): ComparedBuilds {
    const shown = entries[active];
    if (shown === undefined) {
      return { active: null, build: null, diff: null, labels: [] };
    }
    return {
      active,
      build: shown.build,
      diff: { ...diffBuilds(context.requireBuild(), shown.build), stats: [] },
      labels: entries.map((entry) => entry.label),
    };
  }
  function entryAt(index: number): CompareEntry {
    const found = entries[index];
    if (found === undefined) {
      throw new Error(`not found: compared build ${index}`);
    }
    return found;
  }
  function add(build: BuildView, label: string): ComparedBuilds {
    const name = label.trim() === "" ? `Build ${entries.length + 1}` : label;
    entries.push({ build, label: name });
    active = entries.length - 1;
    return view();
  }
  async function edit(index: number, change: ComparedEdit): Promise<ComparedBuilds> {
    const target = entryAt(index);
    function run(fn: (build: BuildView) => BuildView): BuildView {
      target.build = context.recalculate(target.build, fn(target.build));
      return target.build;
    }
    const direct = directEdit(change);
    if (direct === undefined) {
      const { loaded } = context;
      const setCommands = createSetMockCommands(run);
      const skillCommands = createSkillMockCommands(run, { build: () => target.build, loaded });
      await applyEdit({ ...setCommands, ...skillCommands }, change);
    } else {
      run(direct);
    }
    return view();
  }
  return {
    addComparedBuild: async (input, label) => add(context.evaluateInput(input), label),
    addComparedSavedBuild: async (name) => add(context.evaluateSaved(name), savedLabel(name)),
    clear: () => {
      entries.length = 0;
      active = 0;
    },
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
    copyComparedConfig: async (index) =>
      context.edit((build) => copyConfig(build, entryAt(index).build)),
    copyComparedItem: async (index, place, equip) => {
      const raw = itemText(entryAt(index).build, place);
      return context.edit((build) => copyItem(build, { equip, place, raw }));
    },
    copyComparedSpec: async (index, activate) =>
      context.edit((build) => copySpec(build, entryAt(index).build, activate)),
    editComparedBuild: edit,
    getCompareView: async () => view(),
    inspectComparedCalcs: async (index, target, cell) => {
      const { build } = entryAt(index);
      const { loaded } = context;
      const commands = createSkillMockCommands(() => build, { build: () => build, loaded });
      return commands.inspectCalcs(target, cell);
    },
    removeComparedBuild: async (index) => {
      entryAt(index);
      entries.splice(index, 1);
      if (active > index || active >= entries.length) {
        active = Math.max(0, active - 1);
      }
      return view();
    },
    selectComparedBuild: async (index) => {
      entryAt(index);
      active = index;
      return view();
    },
  };
}

export { createMockCompare };
