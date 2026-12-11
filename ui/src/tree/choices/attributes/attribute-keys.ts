// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useCallback, useEffect, useRef } from "react";
import type { PassiveAttribute } from "../../../backend/types";
import { isTextEditing } from "../../../state/use-history-shortcuts";

/** The keys that choose an attribute while the user clicks a node, as in upstream. */
const ATTRIBUTE_KEYS: ReadonlyMap<string, PassiveAttribute> = new Map([
  ["1", "intelligence"],
  ["2", "strength"],
  ["3", "dexterity"],
  ["d", "dexterity"],
  ["i", "intelligence"],
  ["s", "strength"],
]);

/** Upstream checks the keys in this order when the user holds more than one. */
const CHECK_ORDER: readonly PassiveAttribute[] = ["strength", "dexterity", "intelligence"];

/** Tracks the held attribute keys. The result reads the chosen attribute, if a key is down. */
function useHeldAttribute(enabled: boolean): () => PassiveAttribute | undefined {
  const heldRef = useRef(new Map<string, PassiveAttribute>());

  useEffect(() => {
    const held = heldRef.current;
    function onKeyDown(event: KeyboardEvent): void {
      const attribute = ATTRIBUTE_KEYS.get(event.key.toLowerCase());
      const modified = event.ctrlKey || event.metaKey || event.altKey;
      if (attribute !== undefined && !modified && !isTextEditing(event.target)) {
        held.set(event.code, attribute);
      }
    }
    function onKeyUp(event: KeyboardEvent): void {
      held.delete(event.code);
    }
    function onBlur(): void {
      held.clear();
    }
    if (enabled) {
      globalThis.addEventListener("keydown", onKeyDown);
      globalThis.addEventListener("keyup", onKeyUp);
      globalThis.addEventListener("blur", onBlur);
    }
    return (): void => {
      held.clear();
      globalThis.removeEventListener("keydown", onKeyDown);
      globalThis.removeEventListener("keyup", onKeyUp);
      globalThis.removeEventListener("blur", onBlur);
    };
  }, [enabled]);

  return useCallback(() => {
    const held = new Set(heldRef.current.values());
    return CHECK_ORDER.find((attribute) => held.has(attribute));
  }, []);
}

export { useHeldAttribute };
