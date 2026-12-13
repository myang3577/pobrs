// A revision number of an object that the backend replaces after each change.

import { useState } from "react";

const STEP = 1;

/** A number that grows each time `value` is another object. */
function useObjectRevision(value: object): number {
  const [state, setState] = useState({ revision: 0, value });
  if (state.value !== value) {
    const next = { revision: state.revision + STEP, value };
    setState(next);
    return next.revision;
  }
  return state.revision;
}

export { useObjectRevision };
