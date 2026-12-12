// Inline handlers are idiomatic React; modifier indices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly modifier arrays.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemCraftPatch, ModLineTag, TaggedModLine } from "../../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";
import { withKeys } from "../../../../shared/with-keys";

const MOD_TAGS: readonly { readonly value: ModLineTag; readonly label: string }[] = [
  { label: "Explicit", value: "explicit" },
  { label: "Crafted", value: "crafted" },
  { label: "Fractured", value: "fractured" },
  { label: "Implicit", value: "implicit" },
  { label: "Enchant", value: "enchant" },
];

interface CustomModBuilderProps {
  readonly mods: readonly TaggedModLine[];
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** Add and remove tagged item modifiers (Explicit, Crafted, Fractured, Implicit, Enchant). */
function CustomModBuilder({ mods, disabled, onPatch }: CustomModBuilderProps): JSX.Element {
  const [tag, setTag] = useState<ModLineTag>("explicit");
  const [text, setText] = useState("");

  async function submitMod(): Promise<void> {
    const trimmed = text.trim();
    if (trimmed === "") {
      return;
    }
    if (await onPatch({ add_mod: { tag, text: trimmed } })) {
      setText("");
    }
  }

  return (
    <div className="craft-subsection" aria-label="Custom modifier builder">
      <div className="craft-row">
        <select
          aria-label="New modifier tag"
          value={tag}
          disabled={disabled}
          onChange={(event) => {
            const next = MOD_TAGS.find((entry) => entry.value === event.target.value)?.value;
            if (next !== undefined) {
              setTag(next);
            }
          }}
        >
          {MOD_TAGS.map((entry) => (
            <option key={entry.value} value={entry.value}>
              {entry.label}
            </option>
          ))}
        </select>
        <input
          type="text"
          aria-label="New modifier text"
          placeholder="e.g. +80 to maximum Life"
          value={text}
          disabled={disabled}
          onChange={(event) => {
            setText(event.target.value);
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              void submitMod();
            }
          }}
        />
        <button
          type="button"
          disabled={disabled || text.trim() === ""}
          onClick={() => {
            void submitMod();
          }}
        >
          Add mod
        </button>
      </div>
      {mods.length > 0 && (
        <ul className="craft-mod-list" aria-label="Item modifiers">
          {withKeys(mods, (mod) => `${mod.tag}:${mod.text}`).map(({ item: mod, key }, index) => (
            <li key={key} className="craft-mod-row">
              <span className={`craft-tag craft-tag-${mod.tag}`}>{mod.tag}</span>
              <span className="craft-mod-text">{mod.text}</span>
              <button
                type="button"
                disabled={disabled}
                aria-label={`Remove modifier ${mod.text}`}
                onClick={() => {
                  void onPatch({ remove_mod_index: index });
                }}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export { CustomModBuilder };
