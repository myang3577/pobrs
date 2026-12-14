// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemKindTag } from "./list/gem-list";
import type { JSX } from "react";

const SKIP_TAB = -1;

/** The `A` and `S` buttons inside the right edge of the box, from left to right. */
const KIND_BUTTONS: readonly (readonly [GemKindTag, string, string])[] = [
  ["grants_active_skill", "A", "Only show Active gems"],
  ["support", "S", "Only show Support gems"],
];

interface GemKindButtonsProps {
  /** Shows only the gems with the tag of the button. */
  readonly onKind: (kind: GemKindTag) => void;
}

/**
 * The `A` and `S` buttons of a gem combobox, which show only the active or the support gems
 * (`GemSelectControl:Draw`, `sortGemsBy`). The input keeps the focus.
 */
function GemKindButtons({ onKind }: GemKindButtonsProps): JSX.Element {
  return (
    <span className="gem-select-kinds">
      {KIND_BUTTONS.map(([kind, text, title]) => (
        <button
          key={kind}
          type="button"
          tabIndex={SKIP_TAB}
          className="gem-select-kind"
          aria-label={title}
          title={title}
          onMouseDown={(event) => {
            event.preventDefault();
            onKind(kind);
          }}
        >
          {text}
        </button>
      ))}
    </span>
  );
}

export { GemKindButtons };
