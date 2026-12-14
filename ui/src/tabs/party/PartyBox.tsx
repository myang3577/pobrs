import type { JSX } from "react";
import type { PartyBoxView } from "../../backend/types/config";
import { PartyTextBox } from "./PartyTextBox";

interface PartyBoxProps {
  readonly view: PartyBoxView;
  /** Whether the box shows its text for edits, or else its short view. */
  readonly advanced: boolean;
  /** Whether the text box fills the free height of its column. */
  readonly grows: boolean;
  /** Takes the name of the box that gets the focus, or `undefined` when it loses it. */
  readonly onFocusChange: (name?: string) => void;
  readonly onCommit: (name: string, text: string) => void;
}

/** A box of the Party tab: its label, and its text or short view. */
function PartyBox({ view, advanced, grows, onFocusChange, onCommit }: PartyBoxProps): JSX.Element {
  return (
    <section className="party-box" aria-label={view.label} data-grows={advanced && grows}>
      <h3>{view.label}</h3>
      {advanced && (
        <PartyTextBox
          key={view.text}
          view={view}
          onFocusChange={onFocusChange}
          onCommit={onCommit}
        />
      )}
      {!advanced && (
        <ul className="party-summary">
          {view.summary.map((line, index) => (
            <li key={`${String(index)}-${line}`}>{line}</li>
          ))}
        </ul>
      )}
    </section>
  );
}

export { PartyBox };
