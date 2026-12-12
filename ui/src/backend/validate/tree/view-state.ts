import type { CalcMode, SavedViewState, ViewStateChanged } from "../../types";
import {
  expectBoolean,
  expectCount,
  expectNumber,
  expectRecord,
  expectString,
} from "../primitives";

const CALC_MODES: readonly CalcMode[] = ["unbuffed", "buffed", "combat", "effective"];

function parseCalcMode(value: unknown, command: string): CalcMode {
  const mode = CALC_MODES.find((candidate) => candidate === value);
  if (mode === undefined) {
    throw new Error(`Invalid IPC response for ${command}: unknown buff mode ${String(value)}`);
  }
  return mode;
}

/** Validates `view_state` of a build view. */
function parseSavedViewState(value: unknown, command: string): SavedViewState {
  const obj = expectRecord(value, command, "view_state");
  const tree = expectRecord(obj["tree_view"], command, "tree_view");
  const calcs = expectRecord(obj["calcs"], command, "calcs");
  return {
    calcs: {
      buff_mode: parseCalcMode(calcs["buff_mode"], command),
      show_minion: expectBoolean(calcs, "show_minion", command),
      skill_number: expectCount(calcs, "skill_number", command),
    },
    show_item_stat_differences: expectBoolean(obj, "show_item_stat_differences", command),
    tree_view: {
      search: expectString(tree, "search", command),
      show_stat_differences: expectBoolean(tree, "show_stat_differences", command),
      zoom_level: expectNumber(tree, "zoom_level", command),
      zoom_x: expectNumber(tree, "zoom_x", command),
      zoom_y: expectNumber(tree, "zoom_y", command),
    },
  };
}

/** Validates the result of `set_view_state`. */
function parseViewStateChanged(value: unknown): ViewStateChanged {
  const command = "set_view_state";
  const obj = expectRecord(value, command, "result");
  return { is_dirty: expectBoolean(obj, "is_dirty", command) };
}

export { parseSavedViewState, parseViewStateChanged };
