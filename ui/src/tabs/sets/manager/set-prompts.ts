import type { DuplicateSetInput, NamedSetSummary, SetKind } from "../../../backend/types";
import type { SetPromptInput } from "./SetPrompt";

interface SetOperations {
  readonly onCreate: (kind: SetKind, title: string, activate: boolean) => Promise<boolean>;
  readonly onDuplicate: (input: DuplicateSetInput) => Promise<boolean>;
  readonly onRename: (kind: SetKind, id: number, title: string) => Promise<boolean>;
  readonly onDelete: (kind: SetKind, id: number) => Promise<boolean>;
  readonly onMove: (kind: SetKind, from: number, to: number) => Promise<boolean>;
}

const SET_NAMES: Readonly<Record<SetKind, string>> = {
  config_set: "Config Set",
  item_set: "Item Set",
  skill_set: "Skill Set",
  tree_spec: "Tree",
};

interface NameAction {
  readonly action: "New" | "Copy" | "Rename";
  readonly set?: NamedSetSummary | undefined;
}

function setTitle(title: string): string {
  if (title.trim() === "") {
    return "Default";
  }
  return title;
}

function inputLabel(kind: SetKind, create: boolean): string {
  if (kind === "tree_spec") {
    return "Enter name for this passive tree:";
  }
  const name = SET_NAMES[kind].toLowerCase();
  if (create) {
    return `Enter name for new ${name}:`;
  }
  return `Enter name for this ${name}:`;
}

function namePrompt(
  kind: SetKind,
  ops: SetOperations,
  { action, set }: NameAction,
): Extract<SetPromptInput, { readonly save: unknown }> {
  const name = SET_NAMES[kind];
  const tree = kind === "tree_spec";
  const create = set === undefined;
  let initialValue = `New ${name}`;
  let verb: string = action;
  if (set !== undefined) {
    initialValue = setTitle(set.title);
  } else if (!tree) {
    verb = "Create";
  }
  return {
    initialValue,
    label: inputLabel(kind, create),
    save: async (title) => {
      if (set === undefined) {
        return ops.onCreate(kind, title, !tree);
      }
      if (action === "Copy") {
        return ops.onDuplicate({ activate: !tree, kind, setId: set.id, title });
      }
      return ops.onRename(kind, set.id, title);
    },
    title: `${verb} ${name}`,
  };
}

const ITEM_SET_DELETE_DETAIL = "This will not delete any items used by the set.";

function deletePrompt(
  kind: SetKind,
  ops: SetOperations,
  set: NamedSetSummary,
): Extract<SetPromptInput, { readonly remove: unknown }> {
  return {
    ...(kind === "item_set" && { detail: ITEM_SET_DELETE_DETAIL }),
    question: `Are you sure you want to delete '${setTitle(set.title)}'?`,
    remove: async () => ops.onDelete(kind, set.id),
    title: `Delete ${SET_NAMES[kind]}`,
  };
}

export { SET_NAMES, deletePrompt, namePrompt, setTitle };
export type { SetOperations };
