import type { JSX } from "react";

/** The reason that a name with the separator of paths cannot be used. */
function NameHint(): JSX.Element {
  return (
    <p role="note" className="muted">
      A name cannot contain /. Choose the folder in the list.
    </p>
  );
}

export { NameHint };
