// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, SyntheticEvent } from "react";
import type { Game } from "../../backend/types";
import { slotsForGame } from "../../header/game-metadata";
import { useState } from "react";

interface AddSkillGroupFormProps {
  readonly game: Game;
  readonly canEdit: boolean;
  readonly onAddGroup: (label: string | null, slot: string | null) => Promise<boolean>;
}

function optionalField(value: string): string | null {
  const trimmed = value.trim();
  if (trimmed === "") {
    return null;
  }
  return trimmed;
}

function resolveOptionalSlot(slots: readonly string[], current: string): string {
  if (current === "" || slots.includes(current)) {
    return current;
  }
  return "";
}

/** Inline form to append a new skill group to the active skill set. */
function AddSkillGroupForm({ game, canEdit, onAddGroup }: AddSkillGroupFormProps): JSX.Element {
  const [label, setLabel] = useState("");
  const [slot, setSlot] = useState("");
  const slots = slotsForGame(game);
  const effectiveSlot = resolveOptionalSlot(slots, slot);

  async function handleSubmit(event: SyntheticEvent): Promise<void> {
    event.preventDefault();
    if (!canEdit) {
      return;
    }
    const ok = await onAddGroup(optionalField(label), optionalField(effectiveSlot));
    if (ok) {
      setLabel("");
    }
  }

  return (
    <form
      className="form-row add-group-form"
      onSubmit={(event) => {
        void handleSubmit(event);
      }}
    >
      <label>
        Group label
        <input
          type="text"
          aria-label="New group label"
          value={label}
          disabled={!canEdit}
          placeholder="Optional label"
          onChange={(event) => {
            setLabel(event.target.value);
          }}
        />
      </label>
      <label>
        Socket slot
        <select
          aria-label="New group slot"
          value={effectiveSlot}
          disabled={!canEdit}
          onChange={(event) => {
            setSlot(event.target.value);
          }}
        >
          <option value="">None</option>
          {slots.map((entry) => (
            <option key={entry} value={entry}>
              {entry}
            </option>
          ))}
        </select>
      </label>
      <button type="submit" disabled={!canEdit}>
        + Add Skill Group
      </button>
    </form>
  );
}

export { AddSkillGroupForm };
