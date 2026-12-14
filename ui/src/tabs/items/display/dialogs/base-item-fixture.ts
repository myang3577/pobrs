// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BaseItemOption } from "../../../../backend/types";

/** A level 1 ring base for tests. `overrides` change single fields. */
function ringBase(name: string, overrides: Partial<BaseItemOption> = {}): BaseItemOption {
  return {
    base_type_id: null,
    default_slot: "Ring 1",
    item_type: "Ring",
    label: name,
    lines: ["Implicits: 0"],
    name,
    req_level: 1,
    sub_type: null,
    ...overrides,
  };
}

export { ringBase };
