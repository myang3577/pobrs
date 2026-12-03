// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

// A datalist option is a suggestion for the input, not a control that needs its own label.
/* oxlint-disable jsx-a11y/control-has-associated-label */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GameList } from "../use-game-list";
import type { GemOption } from "../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

interface ImbuedSupportFieldProps {
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly imbuedSupport: string | null;
  /** Support gems fill the suggestions. The field also takes a name that is not listed. */
  readonly gems: GameList<GemOption>;
  readonly onSetImbuedSupport: (
    groupIndex: number,
    imbuedSupport: string | null,
  ) => Promise<boolean>;
}

/** A blank name clears the imbued support. */
function optionalName(value: string): string | null {
  const name = value.trim();
  if (name === "") {
    return null;
  }
  return name;
}

/** Imbued Support control of a slotted PoE 1 skill group: view, set, or clear the gem name. */
function ImbuedSupportField({
  groupIndex,
  groupTitle,
  imbuedSupport,
  gems,
  onSetImbuedSupport,
}: ImbuedSupportFieldProps): JSX.Element {
  const [typed, setTyped] = useState<string>();
  const value = typed ?? imbuedSupport ?? "";
  const listId = `imbued-support-gems-${groupIndex}`;
  const supports = gems.items.filter((gem) => gem.is_support);

  async function apply(next: string | null): Promise<void> {
    const ok = await onSetImbuedSupport(groupIndex, next);
    if (ok) {
      setTyped(undefined);
    }
  }

  return (
    <form
      className="form-row imbued-support"
      onSubmit={(event) => {
        event.preventDefault();
        void apply(optionalName(value));
      }}
    >
      <label>
        Imbued Support
        <input
          type="text"
          list={listId}
          value={value}
          aria-label={`Imbued support of ${groupTitle}`}
          placeholder="None"
          onChange={(event) => {
            setTyped(event.target.value);
          }}
        />
      </label>
      <datalist id={listId}>
        {supports.map((gem) => (
          <option key={gem.gem_id} value={gem.name} />
        ))}
      </datalist>
      <button
        type="submit"
        aria-label={`Set imbued support of ${groupTitle}`}
        disabled={value.trim() === (imbuedSupport ?? "")}
      >
        Set
      </button>
      <button
        type="button"
        aria-label={`Clear imbued support of ${groupTitle}`}
        disabled={imbuedSupport === null}
        onClick={() => {
          void apply(null);
        }}
      >
        Clear
      </button>
    </form>
  );
}

export { ImbuedSupportField };
