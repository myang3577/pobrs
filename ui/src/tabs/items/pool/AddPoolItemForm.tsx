// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, SyntheticEvent } from "react";
import type { Game } from "../../../backend/types";
import { useState } from "react";

const TEXTAREA_ROWS = 4;

interface AddPoolItemFormProps {
  readonly game: Game;
  readonly disabled: boolean;
  readonly onAddItem: (rawText: string) => Promise<boolean>;
}

function jewelTemplateForGame(game: Game): string {
  if (game === "poe2") {
    return "Rarity: RARE\nNew Jewel\nSapphire\n+10 to Strength";
  }
  return "Rarity: RARE\nNew Jewel\nCobalt Jewel\n+10 to Strength";
}

/** Form for adding an unequipped item or tree jewel to the build item pool. */
function AddPoolItemForm({ game, disabled, onAddItem }: AddPoolItemFormProps): JSX.Element {
  const [rawText, setRawText] = useState("");
  const [submitting, setSubmitting] = useState(false);

  async function handleSubmit(event: SyntheticEvent): Promise<void> {
    event.preventDefault();
    if (disabled || submitting || rawText.trim() === "") {
      return;
    }
    setSubmitting(true);
    try {
      const ok = await onAddItem(rawText);
      if (ok) {
        setRawText("");
      }
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <form
      className="pool-add-form"
      aria-label="Add item to pool"
      onSubmit={(event) => {
        void handleSubmit(event);
      }}
    >
      <div className="form-row">
        <button
          type="button"
          disabled={disabled || submitting}
          onClick={() => {
            setRawText(jewelTemplateForGame(game));
          }}
        >
          New Jewel Template
        </button>
        <button type="submit" disabled={disabled || submitting || rawText.trim() === ""}>
          Add to pool
        </button>
      </div>
      <textarea
        aria-label="Pool item text"
        rows={TEXTAREA_ROWS}
        value={rawText}
        disabled={disabled || submitting}
        placeholder="Paste unequipped item or tree jewel text..."
        onChange={(event) => {
          setRawText(event.target.value);
        }}
      />
    </form>
  );
}

export { AddPoolItemForm };
