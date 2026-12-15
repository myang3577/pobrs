// Selection state, group actions, and Ctrl+V paste wiring of the Skills tab.

// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

import type { BuildView, Game, SkillGroupView } from "../../../backend/types";
import type { GemOptions, SkillGroupPaste } from "../../../backend/types/gems";
import { useCallback, useMemo, useState } from "react";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import { NEW_TAB_GEM_OPTIONS } from "../options/gem-option-choices";
import { hasImbuedElsewhere } from "../imbued/imbued-slot";
import { useSkillGroupPaste } from "../controls/use-skill-group-paste";

const EMPTY_GROUPS = 0;
const FIRST_GROUP_INDEX = 0;
const INDEX_STEP = 1;
const NO_GROUPS: readonly SkillGroupView[] = [];

interface SelectionState {
  readonly contextKey: string;
  readonly target: "last" | number | undefined;
}

function defaultSelection(groupCount: number): number | undefined {
  if (groupCount > EMPTY_GROUPS) {
    return FIRST_GROUP_INDEX;
  }
  return undefined;
}

function resolveSelectedIndex(
  selection: SelectionState,
  contextKey: string,
  groupCount: number,
): number | undefined {
  let candidate: SelectionState["target"] = defaultSelection(groupCount);
  if (selection.contextKey === contextKey) {
    candidate = selection.target;
  }
  if (candidate === "last") {
    if (groupCount > EMPTY_GROUPS) {
      return groupCount - INDEX_STEP;
    }
    return undefined;
  }
  if (candidate === undefined || candidate >= groupCount) {
    return undefined;
  }
  return candidate;
}

function tabContextKey(game: Game, build: BuildView | undefined): string {
  if (build === undefined) {
    return `${game}:none`;
  }
  return `${game}:${String(build.active_skill_set)}`;
}

function groupAt(
  groups: readonly SkillGroupView[],
  index: number | undefined,
): SkillGroupView | undefined {
  if (index === undefined) {
    return undefined;
  }
  return groups[index];
}

interface SkillGroupHandlers {
  readonly handleNewGroup: () => Promise<void>;
  readonly handleDeleteGroup: (index: number) => Promise<void>;
  readonly handleDeleteAll: () => Promise<void>;
  readonly handleMoveGroup: (fromIndex: number, toIndex: number) => Promise<void>;
  readonly handlePasteGroup: (paste: SkillGroupPaste) => Promise<void>;
}

interface SkillsTabState {
  readonly focusGemTick: number;
  readonly options: GemOptions;
  readonly slotImbuedElsewhere: boolean;
  readonly selectedIndex: number | undefined;
  readonly selectedGroup: SkillGroupView | undefined;
  readonly handleSelect: (target?: number) => void;
  readonly handleNewGroup: () => Promise<void>;
  readonly handleDeleteGroup: (index: number) => Promise<void>;
  readonly handleDeleteAll: () => Promise<void>;
  readonly handleMoveGroup: (fromIndex: number, toIndex: number) => Promise<void>;
}

function useSkillGroupHandlers(
  edits: BuildEdits,
  selectTarget: (target?: SelectionState["target"]) => void,
  bumpFocus: () => void,
): SkillGroupHandlers {
  const handleNewGroup = useCallback(async () => {
    if (await edits.handleAddSkillGroup(null, null)) {
      selectTarget("last");
      bumpFocus();
    }
  }, [bumpFocus, edits, selectTarget]);

  const handleDeleteGroup = useCallback(
    async (index: number) => {
      if (await edits.handleRemoveSkillGroup(index)) {
        selectTarget();
      }
    },
    [edits, selectTarget],
  );

  const handleDeleteAll = useCallback(async () => {
    if (await edits.handleRemoveAllSkillGroups()) {
      selectTarget();
    }
  }, [edits, selectTarget]);

  const handleMoveGroup = useCallback(
    async (fromIndex: number, toIndex: number) => {
      if (await edits.handleMoveSkillGroup(fromIndex, toIndex)) {
        selectTarget(toIndex);
      }
    },
    [edits, selectTarget],
  );

  const handlePasteGroup = useCallback(
    async (paste: SkillGroupPaste) => {
      if (await edits.handlePasteSkillGroup(paste)) {
        selectTarget("last");
      }
    },
    [edits, selectTarget],
  );

  return { handleDeleteAll, handleDeleteGroup, handleMoveGroup, handleNewGroup, handlePasteGroup };
}

/** Manages the selected socket group, list mutations, focus-on-New, and Ctrl+V paste. */
function useSkillsTab(build: BuildView | undefined, game: Game, edits: BuildEdits): SkillsTabState {
  const groups = useMemo(() => build?.skills ?? NO_GROUPS, [build?.skills]);
  const contextKey = tabContextKey(game, build);
  const [selection, setSelection] = useState<SelectionState>(() => ({
    contextKey,
    target: defaultSelection(groups.length),
  }));
  const [focusGemTick, setFocusGemTick] = useState(EMPTY_GROUPS);

  const selectTarget = useCallback(
    (target?: SelectionState["target"]) => {
      setSelection({ contextKey, target });
    },
    [contextKey],
  );
  const bumpFocus = useCallback(() => {
    setFocusGemTick((tick) => tick + INDEX_STEP);
  }, []);
  const handlers = useSkillGroupHandlers(edits, selectTarget, bumpFocus);
  useSkillGroupPaste(build !== undefined, handlers.handlePasteGroup);

  const selectedIndex = resolveSelectedIndex(selection, contextKey, groups.length);
  return {
    focusGemTick,
    handleDeleteAll: handlers.handleDeleteAll,
    handleDeleteGroup: handlers.handleDeleteGroup,
    handleMoveGroup: handlers.handleMoveGroup,
    handleNewGroup: handlers.handleNewGroup,
    handleSelect: selectTarget,
    options: build?.gem_options ?? NEW_TAB_GEM_OPTIONS,
    selectedGroup: groupAt(groups, selectedIndex),
    selectedIndex,
    slotImbuedElsewhere: selectedIndex !== undefined && hasImbuedElsewhere(groups, selectedIndex),
  };
}

export { useSkillsTab };
export type { SkillsTabState };
