// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, react-perf/jsx-no-new-object-as-prop */

import { COLOR_BUTTONS } from "./color-codes";
import type { JSX } from "react";

interface ColorButtonsProps {
  readonly disabled: boolean;
  readonly onColor: (code: string) => void;
}

/** The buttons that color the selected text of the notes. */
function ColorButtons({ disabled, onColor }: ColorButtonsProps): JSX.Element {
  return (
    <div className="notes-color-buttons" role="group" aria-label="Text colors">
      {COLOR_BUTTONS.map(({ code, color, label }) => (
        <button
          key={label}
          type="button"
          disabled={disabled}
          style={{ color }}
          onClick={() => {
            onColor(code);
          }}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

export { ColorButtons };
