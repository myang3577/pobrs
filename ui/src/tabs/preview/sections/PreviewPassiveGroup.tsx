import type { JSX } from "react";
import type { PreviewPassiveEntry } from "./preview-passives";

const EMPTY = 0;

interface PreviewPassiveGroupProps {
  readonly entries: readonly PreviewPassiveEntry[];
  readonly kind: "ascendancy" | "keystone" | "notable";
  readonly title: string;
}

/** A single labeled chip list for keystones, ascendancy notables, or notables. */
function PreviewPassiveGroup({
  entries,
  kind,
  title,
}: PreviewPassiveGroupProps): JSX.Element | undefined {
  if (entries.length === EMPTY) {
    return undefined;
  }
  return (
    <div className="preview-passive-group">
      <h3 className="preview-passive-group-title">{title}</h3>
      <ul className="preview-passive-list" aria-label={title}>
        {entries.map((entry) => (
          <li
            key={entry.id}
            className={`preview-passive-chip preview-passive-chip-${kind}`}
            data-kind={kind}
          >
            {entry.name}
          </li>
        ))}
      </ul>
    </div>
  );
}

export { PreviewPassiveGroup };
