// The DOM ref is a mutable type that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { RefObject } from "react";
import { useEffect } from "react";

/** Focuses the search box on Ctrl+F (Cmd+F on macOS), as upstream config views do. */
function useSearchShortcut(input: RefObject<HTMLInputElement | null>): void {
  useEffect(() => {
    function focusSearch(event: KeyboardEvent): void {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        input.current?.focus();
      }
    }
    document.addEventListener("keydown", focusSearch);
    return (): void => {
      document.removeEventListener("keydown", focusSearch);
    };
  }, [input]);
}

export { useSearchShortcut };
