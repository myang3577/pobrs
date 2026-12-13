import type { PreviewStatGroup, PreviewStatPart } from "./preview-types";
import { Fragment } from "react";
import type { JSX } from "react";

interface PreviewStatGroupRowProps {
  readonly group: PreviewStatGroup;
}

const FIRST = 0;

function renderParts(parts: readonly PreviewStatPart[]): JSX.Element[] {
  return parts.map((part, index) => (
    <Fragment key={part.label ?? part.text}>
      {index > FIRST && <span className="preview-stat-sep"> / </span>}
      <span data-tone={part.tone} title={part.label}>
        {part.text}
      </span>
    </Fragment>
  ));
}

/** A single horizontal row of summary stats for one category. */
function PreviewStatGroupRow({ group }: PreviewStatGroupRowProps): JSX.Element {
  return (
    <section aria-label={group.label} className="preview-stat-group">
      <dl className="preview-stat-row">
        {group.items.map((item) => (
          <div key={item.key} className="preview-stat-item" data-stat={item.key} title={item.title}>
            <dt>{item.label}</dt>
            <dd data-tone={item.tone}>{renderParts(item.parts)}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

export { PreviewStatGroupRow };
