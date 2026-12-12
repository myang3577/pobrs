import type { JSX } from "react";

/** One banner for each warning. */
function WarningList({ warnings }: { readonly warnings: readonly string[] }): JSX.Element {
  return (
    <>
      {warnings.map((warning) => (
        <p key={warning} className="banner warning">
          {warning}
        </p>
      ))}
    </>
  );
}

export { WarningList };
