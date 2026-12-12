import type { JSX } from "react";
import type { PartyBoxView } from "../../backend/types/config";
import { PartyTextBox } from "./PartyTextBox";

interface PartyBoxProps {
  readonly view: PartyBoxView;
  /** Whether the box shows its text for edits, or else its short view. */
  readonly advanced: boolean;
  readonly onCommit: (name: string, text: string) => void;
}

/** A box of the Party tab: its label, and its text or short view. */
function PartyBox({ view, advanced, onCommit }: PartyBoxProps): JSX.Element {
  return (
    <section className="party-box" aria-label={view.label}>
      <h3>{view.label}</h3>
      {advanced && <PartyTextBox key={view.text} view={view} onCommit={onCommit} />}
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
