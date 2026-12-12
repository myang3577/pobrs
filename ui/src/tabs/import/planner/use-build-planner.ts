// State of the build planner export of the Import/Export tab (upstream `ImportTab.lua`).

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildPlannerCommands,
  BuildPlannerSets,
  BuildPlannerText,
} from "../../../backend/types/build-files";
import { useEffect, useRef, useState } from "react";
import type { BuildView } from "../../../backend/types";
import type { PlannerMessage } from "./planner-actions";
import { plannerActions } from "./planner-actions";

const NAME_PLACEHOLDER = "Unnamed Build";
const AUTHOR_PLACEHOLDER = "Author";
/** Position or ID of a set when the build has none. */
const FIRST_SET = 1;

interface BuildPlannerForm {
  readonly name: string;
  readonly author: string;
  readonly description: string;
  readonly generatedItemText: boolean;
  readonly sets: BuildPlannerSets;
}

/** The first set of each kind, which upstream selects when the sets change. */
function firstSets(build: BuildView): BuildPlannerSets {
  return {
    item_set: build.item_sets[0]?.id ?? FIRST_SET,
    skill_set: build.skill_sets[0]?.id ?? FIRST_SET,
    tree_spec: build.tree_specs[0]?.id ?? FIRST_SET,
  };
}

function setsKey(build: BuildView): string {
  const { item_sets, skill_sets, tree_specs } = build;
  return JSON.stringify([tree_specs, skill_sets, item_sets]);
}

function orPlaceholder(value: string, placeholder: string): string {
  if (value === "") {
    return placeholder;
  }
  return value;
}

function plannerText(form: BuildPlannerForm): BuildPlannerText {
  return {
    author: orPlaceholder(form.author, AUTHOR_PLACEHOLDER),
    description: form.description,
    generated_item_text: form.generatedItemText,
    name: orPlaceholder(form.name, NAME_PLACEHOLDER),
  };
}

interface PlannerPath {
  readonly path: string;
  readonly displayPath: string;
  readonly setPath: (path: string) => void;
}

/** The save path: it follows the build name and the tree spec, in the directory of the path. */
function usePlannerPath(
  commands: BuildPlannerCommands,
  name: string,
  treeSpec: number,
): PlannerPath {
  const [pathValue, setPathValue] = useState("");
  // The effect that follows the name reads the latest path without running when it changes.
  const pathRef = useRef("");
  const [displayPath, setDisplayPath] = useState("");
  function setPath(next: string): void {
    pathRef.current = next;
    setPathValue(next);
  }
  const buildName = orPlaceholder(name, NAME_PLACEHOLDER);
  useEffect(() => {
    let active = true;
    const current = pathRef.current || undefined;
    void (async (): Promise<void> => {
      const next = await commands.buildPlannerFilePath(buildName, treeSpec, current);
      if (active) {
        pathRef.current = next;
        setPathValue(next);
      }
    })();
    return (): void => {
      active = false;
    };
  }, [commands, buildName, treeSpec]);
  useEffect(() => {
    let active = true;
    void (async (): Promise<void> => {
      const shown = await commands.buildPlannerDisplayPath(pathValue);
      if (active) {
        setDisplayPath(shown);
      }
    })();
    return (): void => {
      active = false;
    };
  }, [commands, pathValue]);
  return { displayPath, path: pathValue, setPath };
}

interface BuildPlanner {
  readonly form: BuildPlannerForm;
  readonly update: (change: Partial<BuildPlannerForm>) => void;
  readonly path: PlannerPath;
  readonly showFullPath: boolean;
  readonly setShowFullPath: (show: boolean) => void;
  readonly message: PlannerMessage | undefined;
  readonly clearMessage: () => void;
  readonly exportSelected: () => Promise<void>;
  readonly exportLoadouts: () => Promise<void>;
  readonly openFolder: () => Promise<void>;
}

function useBuildPlanner(commands: BuildPlannerCommands, build: BuildView): BuildPlanner {
  const [form, setForm] = useState<BuildPlannerForm>(() => ({
    author: "",
    description: "",
    generatedItemText: true,
    name: "",
    sets: firstSets(build),
  }));
  const [key, setKey] = useState(() => setsKey(build));
  if (key !== setsKey(build)) {
    setKey(setsKey(build));
    setForm({ ...form, sets: firstSets(build) });
  }
  const path = usePlannerPath(commands, form.name, form.sets.tree_spec);
  const [showFullPath, setShowFullPath] = useState(false);
  const [message, setMessage] = useState<PlannerMessage>();
  const actions = plannerActions({
    commands,
    displayPath: path.displayPath,
    path: path.path,
    setMessage,
    sets: form.sets,
    showFullPath,
    text: plannerText(form),
  });
  return {
    clearMessage: () => {
      setMessage(undefined);
    },
    exportLoadouts: async () => actions.exportLoadouts(false),
    exportSelected: async () => actions.exportSelected(false),
    form,
    message,
    openFolder: actions.openFolder,
    path,
    setShowFullPath,
    showFullPath,
    update: (change) => {
      setForm({ ...form, ...change });
    },
  };
}

export { AUTHOR_PLACEHOLDER, NAME_PLACEHOLDER, useBuildPlanner };
export type { BuildPlanner };
