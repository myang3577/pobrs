import type { JSX, ReactNode } from "react";
import { DiffVisibilityProvider } from "../../shared/diff-visibility/DiffVisibilityContext";

function keep(): void {
  // The tests read the toggle from the rendered previews.
}

/** The diff visibility of a build that shows diffs, with Ctrl+D. */
function TestDiffVisibility({ children }: { readonly children: ReactNode }): JSX.Element {
  return (
    <DiffVisibilityProvider shown onChange={keep}>
      {children}
    </DiffVisibilityProvider>
  );
}

export { TestDiffVisibility };
