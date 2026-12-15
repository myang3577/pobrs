import { useEffect, useRef } from "react";
import type { RefObject } from "react";

/** Focuses the element when the form opens, as an upstream popup focuses its first control. */
function useFocusOnOpen<TElement extends HTMLElement>(): RefObject<TElement | null> {
  const ref = useRef<TElement>(null);
  useEffect(() => {
    ref.current?.focus();
  }, []);
  return ref;
}

export { useFocusOnOpen };
