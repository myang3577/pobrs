import type { CalcMode, SavedTimelessFinder, SavedViewState, ViewStateChanged } from "../../types";
import {
  expectBoolean,
  expectCount,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
} from "../primitives";
import type { JsonObject } from "../primitives";

const CALC_MODES: readonly CalcMode[] = ["unbuffed", "buffed", "combat", "effective"];

function parseCalcMode(value: unknown, command: string): CalcMode {
  const mode = CALC_MODES.find((candidate) => candidate === value);
  if (mode === undefined) {
    throw new Error(`Invalid IPC response for ${command}: unknown buff mode ${String(value)}`);
  }
  return mode;
}

function optionalNumber(obj: JsonObject, key: string, command: string): number | undefined {
  return expectNullableNumber(obj, key, command) ?? undefined;
}

function optionalText(obj: JsonObject, key: string, command: string): string | undefined {
  return expectNullableString(obj, key, command) ?? undefined;
}

/** Validates the state of the timeless jewel seed finder. */
function parseSavedTimelessFinder(value: unknown, command: string): SavedTimelessFinder {
  const obj = expectRecord(value, command, "timeless");
  return {
    conqueror: optionalNumber(obj, "conqueror", command),
    devotion_variant1: expectNumber(obj, "devotion_variant1", command),
    devotion_variant2: expectNumber(obj, "devotion_variant2", command),
    fallback_weight_mode: optionalNumber(obj, "fallback_weight_mode", command),
    jewel_type: optionalNumber(obj, "jewel_type", command),
    search_list: optionalText(obj, "search_list", command),
    search_list_fallback: optionalText(obj, "search_list_fallback", command),
    socket: optionalNumber(obj, "socket", command),
    socket_allocate: expectBoolean(obj, "socket_allocate", command),
    socket_filter: expectBoolean(obj, "socket_filter", command),
    socket_filter_distance: expectNumber(obj, "socket_filter_distance", command),
  };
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
      ...(calcs["skill_select_collapsed"] !== undefined && {
        skill_select_collapsed: expectBoolean(calcs, "skill_select_collapsed", command),
      }),
    },
    show_item_stat_differences: expectBoolean(obj, "show_item_stat_differences", command),
    timeless: parseSavedTimelessFinder(obj["timeless"], command),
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
