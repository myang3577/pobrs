// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { JSX, ReactNode } from "react";
import { useEscapeClose } from "./use-escape-close";

interface ChoicePanelProps {
  /** Accessible name. */
  readonly label: string;
  readonly title: string;
  readonly onClose: () => void;
  readonly children: ReactNode;
}

/** A panel above the tree canvas with the choices for one node. Escape closes it. */
function ChoicePanel({ label, title, onClose, children }: ChoicePanelProps): JSX.Element {
  useEscapeClose(onClose);
  return (
    <aside className="mastery-panel" aria-label={label}>
      <div className="mastery-panel-head">
        <strong>{title}</strong>
        <button type="button" onClick={onClose}>
          Close
        </button>
      </div>
      {children}
    </aside>
  );
}

export { ChoicePanel };
