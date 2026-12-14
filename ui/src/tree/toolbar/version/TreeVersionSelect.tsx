// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeVersionOption, TreeVersions } from "../../../backend/types";
import { ConvertVersionModal } from "./ConvertVersionModal";
import type { JSX } from "react";
import { useState } from "react";

interface TreeVersionSelectProps {
  readonly versions: TreeVersions;
  readonly ariaLabel: string;
  /** Converts the active spec to `version`. With `keepOriginal` the old spec stays. */
  readonly onConvert: (version: string, keepOriginal: boolean) => void;
}

/**
 * The tree version drop-down of upstream `TreeTab` and `CompareTab`. It shows the version of the
 * active spec. Another version opens the "Convert to Version X" popup.
 */
function TreeVersionSelect({
  versions,
  ariaLabel,
  onConvert,
}: TreeVersionSelectProps): JSX.Element {
  const [pending, setPending] = useState<TreeVersionOption>();
  function close(): void {
    setPending(undefined);
  }
  return (
    <>
      <select
        aria-label={ariaLabel}
        value={versions.active}
        onChange={(event) => {
          const chosen = versions.options.find((option) => option.version === event.target.value);
          if (chosen !== undefined && chosen.version !== versions.active) {
            setPending(chosen);
          }
        }}
      >
        {versions.options.map((option) => (
          <option key={option.version} value={option.version}>
            {option.label}
          </option>
        ))}
      </select>
      {pending !== undefined && (
        <ConvertVersionModal
          version={pending}
          onConvert={(keepOriginal) => {
            onConvert(pending.version, keepOriginal);
            close();
          }}
          onCancel={close}
        />
      )}
    </>
  );
}

export { TreeVersionSelect };
