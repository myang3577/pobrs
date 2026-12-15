import type { JSX, ReactNode } from "react";
import { useId } from "react";

interface FinderRowProps {
  /** The label left of the control, with upstream's colon. */
  readonly label: string;
  /** Upstream's tooltip of the control. */
  readonly title?: string | undefined;
  /** The control and what follows it on the row. It gets the ID that the label names. */
  readonly children: (id: string) => ReactNode;
}

/** A row of the middle column of upstream's finder: a right-aligned label and its control. */
function FinderRow({ label, title, children }: FinderRowProps): JSX.Element {
  const id = useId();
  return (
    <div className="timeless-row">
      <label htmlFor={id} title={title}>
        {label}
      </label>
      <div className="timeless-row-controls" title={title}>
        {children(id)}
      </div>
    </div>
  );
}

export { FinderRow };
