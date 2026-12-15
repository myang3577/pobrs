// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { NodeDiffPreview } from "../../backend/types";
import { StatDeltaList } from "../../stats/StatDeltaList";
import { useChoicePreview } from "./use-choice-preview";
import { useState } from "react";
import { withKeys } from "../../shared/with-keys";

const NONE = 0;

interface Choice {
  readonly id: string;
  /** Bold first line. */
  readonly name?: string | undefined;
  readonly lines: readonly string[];
}

interface ChoiceListProps {
  readonly choices: readonly Choice[];
  readonly activeId: string | undefined;
  /** The node of the choices. */
  readonly scope: string;
  readonly onSelect: (id: string) => void;
  readonly preview?: ((id: string) => Promise<NodeDiffPreview>) | undefined;
  /** The heading of the stat change of a hovered choice. No heading when absent. */
  readonly previewHeading?: string | undefined;
}

function clearIfMatches(current: string | undefined, id: string): string | undefined {
  if (current === id) {
    return undefined;
  }
  return current;
}

/** The choices for one node. A hover shows the stat change of a choice. */
function ChoiceList(props: ChoiceListProps): JSX.Element {
  const { choices, activeId, scope, onSelect } = props;
  const [hoveredId, setHoveredId] = useState<string>();
  const preview = useChoicePreview({ activeId, hoveredId, load: props.preview, scope });
  return (
    <ul className="mastery-options">
      {choices.map(({ id, lines, name }) => (
        <li key={id}>
          <button
            type="button"
            aria-pressed={activeId === id}
            className="mastery-option"
            onMouseEnter={() => {
              setHoveredId(id);
            }}
            onMouseLeave={() => {
              setHoveredId((current) => clearIfMatches(current, id));
            }}
            onFocus={() => {
              setHoveredId(id);
            }}
            onBlur={() => {
              setHoveredId((current) => clearIfMatches(current, id));
            }}
            onClick={() => {
              onSelect(id);
            }}
          >
            {name !== undefined && <strong>{name}</strong>}
            {withKeys(lines, (line) => `${id}-${line}`).map(({ item: line, key }) => (
              <span key={key}>{line}</span>
            ))}
          </button>
          {hoveredId === id && preview !== undefined && preview.deltas.length > NONE && (
            <div className="mastery-option-preview">
              {props.previewHeading !== undefined && (
                <div className="muted">{props.previewHeading}:</div>
              )}
              <StatDeltaList deltas={preview.deltas} />
            </div>
          )}
        </li>
      ))}
    </ul>
  );
}

export { ChoiceList };
