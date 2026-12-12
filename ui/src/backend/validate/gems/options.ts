// Validator of the Gem Options of a build view.

import type { DefaultGemLevel, GemOptions, GemSortField, SupportGemTypes } from "../../types/gems";
import { expectBoolean, expectNumber, expectRecord, invalidResponse } from "../primitives";
import type { JsonObject } from "../primitives";

const DEFAULT_GEM_LEVELS: readonly DefaultGemLevel[] = [
  "awakenedMaximum",
  "characterLevel",
  "corruptedMaximum",
  "levelOne",
  "normalMaximum",
];

const GEM_SORT_FIELDS: readonly GemSortField[] = [
  "AverageDamage",
  "BleedDPS",
  "CombinedDPS",
  "FullDPS",
  "IgniteDPS",
  "TotalDPS",
  "TotalDot",
  "TotalEHP",
  "TotalPoisonDPS",
];

const SUPPORT_GEM_TYPES: readonly SupportGemTypes[] = ["ALL", "EXCEPTIONAL", "LINEAGE", "NORMAL"];

/** The value of `key` when it is one of `choices`. */
function expectChoice<TChoice extends string>(
  obj: JsonObject,
  [key, choices]: readonly [string, readonly TChoice[]],
  command: string,
): TChoice {
  const found = choices.find((choice) => choice === obj[key]);
  if (found === undefined) {
    throw invalidResponse(command, `expected '${key}' to be one of ${choices.join(", ")}`);
  }
  return found;
}

/** Validates `gem_options` of a build view. */
function parseBuildGemOptions(build: JsonObject, command: string): GemOptions {
  const obj = expectRecord(build["gem_options"], command, "gem_options");
  return {
    default_gem_level: expectChoice(obj, ["default_gem_level", DEFAULT_GEM_LEVELS], command),
    default_gem_quality: expectNumber(obj, "default_gem_quality", command),
    show_legacy_gems: expectBoolean(obj, "show_legacy_gems", command),
    show_support_gem_types: expectChoice(
      obj,
      ["show_support_gem_types", SUPPORT_GEM_TYPES],
      command,
    ),
    sort_gems_by_dps: expectBoolean(obj, "sort_gems_by_dps", command),
    sort_gems_by_dps_field: expectChoice(obj, ["sort_gems_by_dps_field", GEM_SORT_FIELDS], command),
  };
}

export { parseBuildGemOptions };
