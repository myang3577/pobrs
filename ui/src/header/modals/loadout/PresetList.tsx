// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero is the count of an empty list.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { LoadoutPreset, LoadoutSets } from "./loadout-presets";
import type { JSX } from "react";
import { useState } from "react";

interface PresetListProps {
  readonly presets: readonly LoadoutPreset[];
  /** The sets that Save Preset stores. */
  readonly draft: LoadoutSets;
  readonly busy: boolean;
  /** Why the preset cannot apply now. `undefined` when it can. */
  readonly blockedReason: (preset: LoadoutPreset) => string | undefined;
  readonly onApply: (preset: LoadoutPreset) => void;
  readonly onSave: (name: string, sets: LoadoutSets) => boolean;
  readonly onRemove: (name: string) => boolean;
}

/** The error text of a storage write. Empty when the write succeeded. */
function storageMessage(stored: boolean): string {
  if (stored) {
    return "";
  }
  return "Could not store the loadout presets.";
}

/** Saved loadout presets with Apply and Delete, and a form that saves the selected sets. */
function PresetList({
  presets,
  draft,
  busy,
  blockedReason,
  onApply,
  onSave,
  onRemove,
}: PresetListProps): JSX.Element {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const trimmed = name.trim();
  return (
    <section className="loadout-presets" aria-label="Loadout presets">
      <h3>Presets</h3>
      {presets.length === 0 && <p className="muted">No saved presets.</p>}
      {presets.length > 0 && (
        <ul>
          {presets.map((preset) => {
            const reason = blockedReason(preset);
            return (
              <li key={preset.name}>
                <span>{preset.name}</span>
                <button
                  type="button"
                  aria-label={`Apply preset ${preset.name}`}
                  title={reason}
                  disabled={busy || reason !== undefined}
                  onClick={() => {
                    onApply(preset);
                  }}
                >
                  Apply
                </button>
                <button
                  type="button"
                  aria-label={`Delete preset ${preset.name}`}
                  onClick={() => {
                    setError(storageMessage(onRemove(preset.name)));
                  }}
                >
                  Delete
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <form
        className="loadout-preset-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (trimmed === "") {
            return;
          }
          const saved = onSave(trimmed, draft);
          if (saved) {
            setName("");
          }
          setError(storageMessage(saved));
        }}
      >
        <input
          aria-label="Preset name"
          placeholder="Preset name, e.g. Mapping"
          value={name}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
        <button type="submit" disabled={trimmed === ""}>
          Save Preset
        </button>
      </form>
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
    </section>
  );
}

export { PresetList };
