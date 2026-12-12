// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { colorSelection, coloredParts } from "./color-codes";
import { useLayoutEffect, useRef, useState } from "react";
import { ColorButtons } from "./ColorButtons";
import type { ColoredText } from "./color-codes";
import type { JSX } from "react";
import type { TabDrafts } from "../../state/use-tab-drafts";
import { useNotesZoom } from "./use-notes-zoom";

const START = 0;

interface NotesEditorProps {
  readonly text: string;
  readonly onChange: (text: string) => void;
  /** Keep the zoom for the build generation, so that it outlives a tab switch. */
  readonly drafts: TabDrafts;
  readonly buildGeneration: number;
}

/** The class of a part of the text. */
function partClass({ isCode }: ColoredText): string | undefined {
  if (isCode) {
    return "notes-code";
  }
  return undefined;
}

/** The text in its colors. `showCodes` also shows the color codes. */
function renderColors(text: string, showCodes: boolean): readonly JSX.Element[] {
  return coloredParts(text)
    .filter((part) => showCodes || !part.isCode)
    .map((part) => (
      <span key={part.start} className={partClass(part)} style={{ color: part.color }}>
        {part.text}
      </span>
    ));
}

/** The label of the button that shows or hides the color codes. */
function toggleLabel(showCodes: boolean): string {
  if (showCodes) {
    return "Hide Color Codes";
  }
  return "Show Color Codes";
}

/**
 * The notes with their colors. The text area lies over the colored text, and its own text is
 * transparent, so both must have the same font and size.
 */
function NotesEditor({ text, onChange, drafts, buildGeneration }: NotesEditorProps): JSX.Element {
  const [showCodes, setShowCodes] = useState(true);
  const { size, zoomTarget } = useNotesZoom({ buildGeneration, drafts });
  const areaRef = useRef<HTMLTextAreaElement>(null);
  // Where the caret goes after a color button changed the text.
  const [caret, setCaret] = useState<number>();
  useLayoutEffect(() => {
    if (caret !== undefined) {
      areaRef.current?.focus();
      areaRef.current?.setSelectionRange(caret, caret);
    }
  }, [caret, text]);

  function color(code: string): void {
    const area = areaRef.current;
    if (area === null) {
      return;
    }
    const { selectionStart, selectionEnd } = area;
    const colored = colorSelection(text.slice(selectionStart, selectionEnd), code);
    onChange(text.slice(START, selectionStart) + colored + text.slice(selectionEnd));
    setCaret(selectionStart + colored.length);
  }

  return (
    <>
      <div className="notes-toolbar">
        <ColorButtons disabled={!showCodes} onColor={color} />
        <button
          type="button"
          onClick={() => {
            setShowCodes(!showCodes);
          }}
        >
          {toggleLabel(showCodes)}
        </button>
      </div>
      <div ref={zoomTarget} className="notes-text" style={{ fontSize: `${size}px` }}>
        <pre aria-hidden={showCodes}>
          {renderColors(text, showCodes)}
          {"\n"}
        </pre>
        {showCodes && (
          <textarea
            ref={areaRef}
            aria-label="Build notes"
            value={text}
            onChange={(event) => {
              setCaret(undefined);
              onChange(event.target.value);
            }}
          />
        )}
      </div>
    </>
  );
}

export { NotesEditor };
