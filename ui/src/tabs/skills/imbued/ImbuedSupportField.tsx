// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

// A datalist option is a suggestion for the input, not a control that needs its own label.
/* oxlint-disable jsx-a11y/control-has-associated-label */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GameList } from "../../use-game-list";
import type { GemOption } from "../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

/** Upstream `imbuedTooltipText` of `GemSelectControl.lua`. */
const IMBUED_TOOLTIP =
  '"Socketed in" item must be set in order to add an imbued support.\nOnly one imbued support is allowed per item.';

interface ImbuedSupportFieldProps {
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly imbuedSupport: string | null;
  /**
   * The group has no slot, or another group in its slot holds an imbued support, so this group
   * cannot set one (upstream `isImbuedEnabled`).
   */
  readonly disabled: boolean;
  /** Support gems that can be imbued fill the suggestions. */
  readonly gems: GameList<GemOption>;
  readonly onSetImbuedSupport: (
    groupIndex: number,
    imbuedSupport: string | null,
  ) => Promise<boolean>;
}

/** The support gem whose name is `value`, ignoring case and spaces at the ends. */
function supportNamed(supports: readonly GemOption[], value: string): string | undefined {
  const name = value.trim().toLowerCase();
  return supports.find((gem) => gem.name.toLowerCase() === name)?.name;
}

/**
 * `Imbued Support:` of a `PoE` 1 skill group: picking a support gem sets it, and `x` removes it.
 * Leaving the field blank removes it too, and other text goes back to the saved support.
 */
function ImbuedSupportField({
  groupIndex,
  groupTitle,
  imbuedSupport,
  disabled,
  gems,
  onSetImbuedSupport,
}: ImbuedSupportFieldProps): JSX.Element {
  const [typed, setTyped] = useState<string>();
  const value = typed ?? imbuedSupport ?? "";
  const listId = `imbued-support-gems-${groupIndex}`;
  const supports = gems.items.filter((gem) => gem.can_imbue);

  async function apply(next: string | null): Promise<void> {
    const ok = next === imbuedSupport || (await onSetImbuedSupport(groupIndex, next));
    if (ok) {
      setTyped(undefined);
    }
  }

  function commitTyped(text: string): void {
    const picked = supportNamed(supports, text);
    if (picked !== undefined) {
      void apply(picked);
    } else if (text.trim() === "") {
      void apply(null);
    } else {
      setTyped(undefined);
    }
  }

  return (
    <div className="skill-group-controls imbued-support">
      <label className="gem-field">
        Imbued Support:{" "}
        <input
          type="text"
          list={listId}
          className="imbued-support-input"
          value={value}
          disabled={disabled}
          title={IMBUED_TOOLTIP}
          aria-label={`Imbued support of ${groupTitle}`}
          onChange={(event) => {
            const next = event.target.value;
            setTyped(next);
            const picked = supportNamed(supports, next);
            if (picked !== undefined) {
              void apply(picked);
            }
          }}
          onBlur={() => {
            if (typed !== undefined) {
              commitTyped(typed);
            }
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter" && typed !== undefined) {
              commitTyped(typed);
            }
          }}
        />
      </label>
      <datalist id={listId}>
        {supports.map((gem) => (
          <option key={gem.gem_id} value={gem.name} />
        ))}
      </datalist>
      <button
        type="button"
        className="gem-delete"
        aria-label={`Remove imbued support of ${groupTitle}`}
        title="Remove this imbued support."
        disabled={disabled}
        onClick={() => {
          void apply(null);
        }}
      >
        x
      </button>
    </div>
  );
}

export { ImbuedSupportField };
