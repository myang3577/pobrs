// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Tauri `Option<String>` arguments use JSON null.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TattooView, TreeNodeView } from "../../../backend/types";
import { useCallback, useState } from "react";
import { ChoiceList } from "../ChoiceList";
import { ChoicePanel } from "../ChoicePanel";
import type { JSX } from "react";
import type { TattooChoices } from "./use-tattoo-choice";

/** The tattoos that a character can have. Upstream shows a higher count in red. */
const MAX_TATTOOS = 50;

interface TattooPickerProps {
  readonly node: TreeNodeView;
  /** The tattoos that the node accepts. */
  readonly tattoos: readonly TattooView[];
  readonly choices: TattooChoices;
  readonly onClose: () => void;
}

function matches(tattoo: TattooView, query: string): boolean {
  const text = [tattoo.name, ...tattoo.stats].join("\n").toLowerCase();
  return text.includes(query.trim().toLowerCase());
}

function countClass(used: number): string {
  if (used > MAX_TATTOOS) {
    return "diff-neg";
  }
  return "muted";
}

/** The name of the tattoo on the node. */
function activeTattoo(node: TreeNodeView): string | undefined {
  if (node.replaced === true) {
    return node.name;
  }
  return undefined;
}

interface TattooFilterProps {
  readonly query: string;
  readonly showLegacy: boolean;
  readonly onQuery: (query: string) => void;
  readonly onShowLegacy: (show: boolean) => void;
}

function renderFilter(props: TattooFilterProps): JSX.Element {
  return (
    <>
      <input
        type="search"
        aria-label="Filter tattoos"
        placeholder="Filter..."
        value={props.query}
        onChange={(event) => {
          props.onQuery(event.target.value);
        }}
      />
      <label>
        <input
          type="checkbox"
          checked={props.showLegacy}
          onChange={(event) => {
            props.onShowLegacy(event.target.checked);
          }}
        />
        Show legacy tattoos
      </label>
    </>
  );
}

/** The picker of the tattoo or runegraft of a `PoE` 1 node. */
function TattooPicker({ node, tattoos, choices, onClose }: TattooPickerProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [showLegacy, setShowLegacy] = useState(false);
  const { onSetTattoo, previewTattoo, used } = choices;
  const active = activeTattoo(node);
  const preview = useCallback(
    async (name: string) => previewTattoo(node.id, name),
    [node.id, previewTattoo],
  );
  function choose(name: string | null): void {
    onSetTattoo(node.id, name);
    onClose();
  }
  const shown = tattoos.filter(
    (tattoo) => (showLegacy || !tattoo.legacy) && matches(tattoo, query),
  );
  return (
    <ChoicePanel label={`Tattoos for ${node.name}`} title={node.name} onClose={onClose}>
      {renderFilter({ onQuery: setQuery, onShowLegacy: setShowLegacy, query, showLegacy })}
      <ChoiceList
        choices={shown.map(({ name, stats }) => ({ id: name, lines: stats, name }))}
        activeId={active}
        scope={String(node.id)}
        onSelect={choose}
        preview={preview}
      />
      <div className="mastery-panel-actions">
        <span className={countClass(used)}>
          Tattoos: {used}/{MAX_TATTOOS}
        </span>
        {active !== undefined && (
          <button
            type="button"
            onClick={() => {
              choose(null);
            }}
          >
            Reset node
          </button>
        )}
      </div>
    </ChoicePanel>
  );
}

export { TattooPicker };
