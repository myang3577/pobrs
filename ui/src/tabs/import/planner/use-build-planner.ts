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
import { useCallback, useEffect, useRef, useState } from "react";
import type { BuildView } from "../../../backend/types";
import type { DraftSlot } from "../../../state/use-tab-drafts";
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
  readonly sets: BuildPlannerSets;
}

/** The controls of the section, which stay when the workspace unmounts the tab. */
interface BuildPlannerDraft {
  readonly form: BuildPlannerForm;
  /** The sets of the build that `form.sets` belongs to. */
  readonly setsKey: string;
  readonly path: string;
  readonly showFullPath: boolean;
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

function initialDraft(build: BuildView): BuildPlannerDraft {
  return {
    form: { author: "", description: "", name: "", sets: firstSets(build) },
    path: "",
    setsKey: setsKey(build),
    showFullPath: false,
  };
}

function orPlaceholder(value: string, placeholder: string): string {
  if (value === "") {
    return placeholder;
  }
  return value;
}

function plannerText(form: BuildPlannerForm, generatedItemText: boolean): BuildPlannerText {
  return {
    author: orPlaceholder(form.author, AUTHOR_PLACEHOLDER),
    description: form.description,
    generated_item_text: generatedItemText,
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
  draft: BuildPlannerDraft,
  update: (change: Partial<BuildPlannerDraft>) => void,
): PlannerPath {
  // The effect that follows the name reads the latest path without running when it changes.
  const pathRef = useRef(draft.path);
  const [displayPath, setDisplayPath] = useState("");
  function setPath(next: string): void {
    pathRef.current = next;
    update({ path: next });
  }
  const buildName = orPlaceholder(draft.form.name, NAME_PLACEHOLDER);
  const treeSpec = draft.form.sets.tree_spec;
  useEffect(() => {
    let active = true;
    const current = pathRef.current || undefined;
    void (async (): Promise<void> => {
      const next = await commands.buildPlannerFilePath(buildName, treeSpec, current);
      if (active) {
        pathRef.current = next;
        update({ path: next });
      }
    })();
    return (): void => {
      active = false;
    };
  }, [commands, buildName, treeSpec, update]);
  useEffect(() => {
    let active = true;
    void (async (): Promise<void> => {
      const shown = await commands.buildPlannerDisplayPath(draft.path);
      if (active) {
        setDisplayPath(shown);
      }
    })();
    return (): void => {
      active = false;
    };
  }, [commands, draft.path]);
  return { displayPath, path: draft.path, setPath };
}

/** Where the section keeps its controls: a slot of the workbench, for one build. */
interface KeptPlanner {
  readonly slot: DraftSlot<BuildPlannerDraft>;
  /** The build generation. */
  readonly scope: string;
}

/** The controls of the section, kept in `kept` so that a tab switch does not reset them. */
function usePlannerDraft(
  build: BuildView,
  kept: KeptPlanner,
): readonly [BuildPlannerDraft, (change: Partial<BuildPlannerDraft>) => void] {
  const { slot, scope } = kept;
  const [draft, setDraft] = useState<BuildPlannerDraft>(
    () => slot.read(scope) ?? initialDraft(build),
  );
  const update = useCallback(
    (change: Partial<BuildPlannerDraft>) => {
      setDraft((current) => {
        const next = { ...current, ...change };
        slot.write(scope, next);
        return next;
      });
    },
    [slot, scope],
  );
  // Upstream selects the first sets again when the sets of the build change.
  const key = setsKey(build);
  if (draft.setsKey !== key) {
    const next = { ...draft, form: { ...draft.form, sets: firstSets(build) }, setsKey: key };
    slot.write(scope, next);
    setDraft(next);
  }
  return [draft, update];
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

function useBuildPlanner(
  commands: BuildPlannerCommands,
  build: BuildView,
  kept: KeptPlanner,
): BuildPlanner {
  const [draft, updateDraft] = usePlannerDraft(build, kept);
  const { form, showFullPath } = draft;
  const path = usePlannerPath(commands, draft, updateDraft);
  const [message, setMessage] = useState<PlannerMessage>();
  const actions = plannerActions({
    commands,
    displayPath: path.displayPath,
    path: path.path,
    setMessage,
    sets: form.sets,
    showFullPath,
    text: plannerText(form, build.build_planner.generated_item_text),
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
    setShowFullPath: (show) => {
      updateDraft({ showFullPath: show });
    },
    showFullPath,
    update: (change) => {
      updateDraft({ form: { ...form, ...change } });
    },
  };
}

export { AUTHOR_PLACEHOLDER, NAME_PLACEHOLDER, useBuildPlanner };
export type { BuildPlanner, BuildPlannerDraft };
