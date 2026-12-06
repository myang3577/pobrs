// Validation of the set snapshots that mock exports embed next to the build.

import type { BuildView, SetKind } from "../../types";
import type { SetSnapshot, SetSnapshots } from "./snapshots";
import { captureSnapshot, storeSnapshot } from "./snapshots";
import {
  expectArray,
  expectBoolean,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
} from "../../validate/primitives";
import { parseBuildView } from "../../validate/build-view";

const COMMAND = "import_build";
const FIRST_SET_ID = 1;
const SET_KINDS: readonly SetKind[] = ["tree_spec", "item_set", "skill_set", "config_set"];

function parseItemSetSnapshot(value: unknown): SetSnapshot {
  const entry = expectRecord(value, COMMAND, "item set snapshot");
  const items = expectArray(entry, "items", COMMAND).map((ref) => {
    const slotRef = expectRecord(ref, COMMAND, "item set slot");
    return {
      active: expectBoolean(slotRef, "active", COMMAND),
      id: expectNumber(slotRef, "id", COMMAND),
      slot: expectString(slotRef, "slot", COMMAND),
    };
  });
  const useSecond = expectBoolean(entry, "use_second_weapon_set", COMMAND);
  return { data: { items, use_second_weapon_set: useSecond }, kind: "item_set" };
}

/** Validates one snapshot by overlaying its fields on the build and parsing the result. */
function parseSnapshot(build: BuildView, kind: SetKind, value: unknown): SetSnapshot {
  if (kind === "item_set") {
    return parseItemSetSnapshot(value);
  }
  const entry = expectRecord(value, COMMAND, `${kind} snapshot`);
  return captureSnapshot(parseBuildView({ ...build, ...entry }, COMMAND), kind);
}

/** Parses the inactive set snapshots of an exported mock build. */
function parseSetSnapshots(value: unknown, build: BuildView): SetSnapshots {
  const record = expectRecord(value, COMMAND, "sets");
  let snapshots: SetSnapshots = { config_set: {}, item_set: {}, skill_set: {}, tree_spec: {} };
  for (const kind of SET_KINDS) {
    for (const [key, entry] of Object.entries(expectRecord(record[kind], COMMAND, kind))) {
      const id = Number(key);
      if (!Number.isInteger(id) || id < FIRST_SET_ID) {
        throw invalidResponse(COMMAND, `expected ${kind} snapshot ID, got '${key}'`);
      }
      snapshots = storeSnapshot(snapshots, id, parseSnapshot(build, kind, entry));
    }
  }
  return snapshots;
}

export { parseSetSnapshots };
